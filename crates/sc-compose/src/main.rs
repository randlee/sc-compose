mod cli;
mod cli_reference;
mod command_error;
mod commands;
mod config;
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
    let settings = match config::load(&cli) {
        Ok(settings) => settings,
        Err(error) => {
            report_error(&error, command_wants_json(&cli.command));
            return error.exit_code;
        }
    };
    for warning in &settings.warnings {
        eprintln!("warning: {warning}");
    }
    let log_root = settings.log_root.clone();
    run_cli_with_settings(cli, &settings, |json| {
        observability::build_logger_for_root(log_root, json)
    })
}

#[cfg(test)]
fn run_cli_with_logger<F>(cli: Cli, build_logger: F) -> i32
where
    F: FnOnce(bool) -> Result<Logger, CommandError>,
{
    let settings = config::load(&cli).expect("test current directory");
    run_cli_with_settings(cli, &settings, build_logger)
}

fn run_cli_with_settings<F>(
    cli: Cli,
    settings: &sc_compose_config::Settings,
    build_logger: F,
) -> i32
where
    F: FnOnce(bool) -> Result<Logger, CommandError>,
{
    let wants_json = command_wants_json(&cli.command);
    let logger = match build_logger(wants_json) {
        Ok(logger) => logger,
        Err(error) => {
            report_error(&error, wants_json);
            return error.exit_code;
        }
    };
    let (code, _observer) = run_cli_with_observer_and_settings(
        cli,
        wants_json,
        observer_impl::CliObserver::new(logger),
        settings,
    );
    code
}

#[cfg(test)]
fn run_cli_with_observer(
    cli: Cli,
    wants_json: bool,
    observer: observer_impl::CliObserver,
) -> (i32, observer_impl::CliObserver) {
    let settings = config::load(&cli).expect("test current directory");
    run_cli_with_observer_and_settings(cli, wants_json, observer, &settings)
}

fn run_cli_with_observer_and_settings(
    cli: Cli,
    wants_json: bool,
    mut observer: observer_impl::CliObserver,
    settings: &sc_compose_config::Settings,
) -> (i32, observer_impl::CliObserver) {
    let code = CliRun {
        cli,
        observer: &mut observer,
        wants_json,
        settings,
    }
    .execute();
    observer.shutdown();
    (code, observer)
}

struct CliRun<'a> {
    cli: Cli,
    observer: &'a mut observer_impl::CliObserver,
    wants_json: bool,
    settings: &'a sc_compose_config::Settings,
}

impl CliRun<'_> {
    fn execute(self) -> i32 {
        match commands::dispatch::run(self.cli, self.observer, self.settings) {
            Ok(code) => code,
            Err(mut error) => {
                let decorated = config::decorate(&mut error.diagnostics, &self.settings.roots);
                if decorated && !self.wants_json {
                    eprintln!("{error}{}", self.settings.roots.describe());
                } else {
                    report_error(&error, self.wants_json);
                }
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
    payload: impl Serialize,
    diagnostics: Vec<sc_composer::Diagnostic>,
) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(&json_output::envelope(payload, diagnostics)?)?
    );
    Ok(())
}

fn print_json_error(error: &CommandError, diagnostics: Vec<Diagnostic>) {
    if let Err(print_error) = print_json(serde_json::json!({}), diagnostics) {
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
