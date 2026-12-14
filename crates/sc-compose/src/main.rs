mod cli;
mod cli_reference;
mod command_error;
mod commands;
mod config_context;
mod exit_codes;
mod help_topics;
mod json_output;
#[cfg(test)]
mod main_tests;
mod observability;
mod observer_impl;
mod path_utils;
mod render_request;
mod reporting;
mod template_store;
mod var_file;

use anyhow::{Result, anyhow};
use clap::error::ErrorKind;
use mimalloc::MiMalloc;
use sc_composer::{Diagnostic, DiagnosticCode};
use serde::Serialize;

use crate::cli::{Cli, command_wants_json, parse_cli_from, raw_args_want_json};
pub(crate) use crate::command_error::CommandError;
use sc_observability::v2::Logger;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() {
    let raw_args = std::env::args_os().collect::<Vec<_>>();
    let wants_json = raw_args_want_json(raw_args.iter().cloned());
    let code = match parse_cli_from(raw_args) {
        Ok(cli) => run_cli(cli),
        Err(error) => report_cli_parse_error(&error, wants_json),
    };
    std::process::exit(code);
}

fn print_rendered(rendered: &str, use_stderr: bool) {
    if use_stderr {
        eprint!("{rendered}");
    } else {
        print!("{rendered}");
    }
}

fn report_cli_parse_error(error: &clap::Error, wants_json: bool) -> i32 {
    let rendered = error.render().to_string();
    if matches!(
        error.kind(),
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
    ) {
        print_rendered(&rendered, error.use_stderr());
        return error.exit_code();
    }

    let command_error = CommandError::usage_with_code(
        anyhow!(rendered.trim_end().to_owned()),
        DiagnosticCode::ErrConfigParse,
    );
    if wants_json {
        report_error(&command_error, true);
    } else {
        print_rendered(&rendered, error.use_stderr());
    }

    command_error.exit_code
}

fn run_cli(cli: Cli) -> i32 {
    run_cli_with_logger(cli, |log_root, wants_json| {
        observability::build_logger_for_root(log_root, wants_json)
    })
}

fn run_cli_with_logger<F>(cli: Cli, build_logger: F) -> i32
where
    F: FnOnce(std::path::PathBuf, bool) -> Result<Logger, CommandError>,
{
    let wants_json = command_wants_json(&cli.command);
    let context = match config_context::CommandContext::load(&cli) {
        Ok(context) => context,
        Err(error) => {
            let error = CommandError::usage_with_code(error, DiagnosticCode::ErrConfigParse);
            report_error(&error, wants_json);
            return error.exit_code;
        }
    };
    if !wants_json {
        for warning in &context.settings.warnings {
            eprintln!("{}", config_context::format_config_warning(warning));
        }
    }
    let logger = match build_logger(context.settings.log_root.value.clone(), wants_json) {
        Ok(logger) => logger,
        Err(error) => {
            report_error_with_context(&error, wants_json, &context);
            return error.exit_code;
        }
    };
    let (code, _observer) = run_cli_with_observer_and_context(
        cli,
        wants_json,
        observer_impl::CliObserver::new(logger),
        &context,
    );
    code
}

#[cfg(test)]
fn run_cli_with_observer(
    cli: Cli,
    wants_json: bool,
    observer: observer_impl::CliObserver,
) -> (i32, observer_impl::CliObserver) {
    let context = config_context::CommandContext::load(&cli).expect("test configuration");
    run_cli_with_observer_and_context(cli, wants_json, observer, &context)
}

fn run_cli_with_observer_and_context(
    cli: Cli,
    wants_json: bool,
    mut observer: observer_impl::CliObserver,
    context: &config_context::CommandContext,
) -> (i32, observer_impl::CliObserver) {
    let code = CliRun {
        cli,
        observer: &mut observer,
        wants_json,
        context,
    }
    .execute();
    observer.shutdown();
    (code, observer)
}

struct CliRun<'a> {
    cli: Cli,
    observer: &'a mut observer_impl::CliObserver,
    wants_json: bool,
    context: &'a config_context::CommandContext,
}

impl CliRun<'_> {
    fn execute(self) -> i32 {
        match commands::dispatch::run(self.cli, self.observer, self.context) {
            Ok(code) => code,
            Err(error) => {
                report_error_with_context(&error, self.wants_json, self.context);
                error.exit_code
            }
        }
    }
}

pub(crate) fn print_diagnostic_messages(diagnostics: &[Diagnostic]) {
    for diagnostic in diagnostics {
        println!("{}", diagnostic.message);
    }
}

pub(crate) fn print_json(
    context: Option<&config_context::CommandContext>,
    payload: impl Serialize,
    mut diagnostics: Vec<sc_composer::Diagnostic>,
) -> Result<()> {
    if let Some(context) = context {
        diagnostics.extend(context.diagnostics.iter().cloned());
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json_output::envelope(payload, diagnostics))?
    );
    Ok(())
}

fn print_json_error(error: &CommandError, diagnostics: Vec<Diagnostic>) {
    if let Err(print_error) = print_json(None, serde_json::json!({}), diagnostics) {
        eprintln!("{error}");
        eprintln!("{print_error:#}");
    }
}

fn report_error(error: &CommandError, wants_json: bool) {
    if wants_json {
        print_json_error(error, error.diagnostics.clone());
    } else {
        eprintln!("{error}");
    }
}

fn report_error_with_context(
    error: &CommandError,
    wants_json: bool,
    context: &config_context::CommandContext,
) {
    let mut diagnostics = error.diagnostics.clone();
    let escaped = diagnostics.iter().any(|diagnostic| {
        matches!(
            diagnostic.code,
            DiagnosticCode::ErrResolveEscape | DiagnosticCode::ErrIncludeEscape
        )
    });
    let roots = context.settings.root_report().join("\n");
    if escaped && !roots.is_empty() {
        for diagnostic in &mut diagnostics {
            if matches!(
                diagnostic.code,
                DiagnosticCode::ErrResolveEscape | DiagnosticCode::ErrIncludeEscape
            ) {
                diagnostic.message.push_str("\nAllowed roots:\n");
                diagnostic.message.push_str(&roots);
            }
        }
    }
    if wants_json {
        if let Err(print_error) = print_json(Some(context), serde_json::json!({}), diagnostics) {
            eprintln!("{error}\n{print_error:#}");
        }
    } else {
        eprintln!("{error}");
        if escaped && !roots.is_empty() {
            eprintln!("Allowed roots:\n{roots}");
        }
    }
}
