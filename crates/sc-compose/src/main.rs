/// Fill the named message template with `Display` arguments.
macro_rules! msg {
    ($name:ident $(, $arg:expr)*) => {
        sc_composer::fill($crate::messages::$name, &[$(&$arg),*])
    };
}
mod messages;
mod messages_tests;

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
mod render_request;

use anyhow::{Result, anyhow};
use clap::error::ErrorKind;
use mimalloc::MiMalloc;
use sc_composer::{Diagnostic, DiagnosticCode};
use serde::Serialize;
use std::io::Write as _;

use crate::cli::{Cli, parse_cli_from, raw_args_want_json};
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

fn print_rendered(rendered: &str, use_stderr: bool) -> Result<(), CommandError> {
    if use_stderr {
        eprint!("{rendered}");
        Ok(())
    } else {
        write_stdout(format_args!("{rendered}"), false)
    }
}

pub(crate) fn write_stdout(
    args: std::fmt::Arguments<'_>,
    newline: bool,
) -> Result<(), CommandError> {
    let mut stdout = std::io::stdout().lock();
    let result = if newline {
        writeln!(stdout, "{args}")
    } else {
        write!(stdout, "{args}")
    };
    result
        .and_then(|()| stdout.flush())
        .map_err(|error| CommandError::render_write(anyhow!(error)))
}

#[macro_export]
macro_rules! checked_println {
    () => {{
        $crate::write_stdout(format_args!(""), true)?;
    }};
    ($($arg:tt)*) => {{
        $crate::write_stdout(format_args!($($arg)*), true)?;
    }};
}

#[macro_export]
macro_rules! checked_print {
    () => {{
        $crate::write_stdout(format_args!(""), false)?;
    }};
    ($($arg:tt)*) => {{
        $crate::write_stdout(format_args!($($arg)*), false)?;
    }};
}

fn report_cli_parse_error(error: &clap::Error, wants_json: bool) -> i32 {
    let rendered = error.render().to_string();
    if matches!(
        error.kind(),
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
    ) {
        if let Err(write_error) = print_rendered(&rendered, error.use_stderr()) {
            eprintln!("{write_error}");
            return write_error.exit_code;
        }
        return error.exit_code();
    }

    let command_error = CommandError::coded(
        anyhow!(rendered.trim_end().to_owned()),
        DiagnosticCode::ErrConfigParse,
    );
    if wants_json {
        return report_error(&command_error, true, None);
    } else if let Err(write_error) = print_rendered(&rendered, error.use_stderr()) {
        eprintln!("{write_error}");
        return write_error.exit_code;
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
    let wants_json = cli.json;
    let context = match config_context::CommandContext::load(&cli) {
        Ok(context) => context,
        Err(error) => {
            let error = CommandError::coded(error, DiagnosticCode::ErrConfigParse);
            return report_error(&error, wants_json, None);
        }
    };
    if !wants_json {
        for warning in &context.settings.warnings {
            eprintln!("{}", warning.coded_message());
        }
    }
    let logger = match build_logger(context.settings.log_root.clone(), wants_json) {
        Ok(logger) => logger,
        Err(error) => {
            return report_error(&error, wants_json, Some(&context));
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
    let code = match commands::dispatch::run(cli, &mut observer, context) {
        Ok(code) => code,
        Err(error) => report_error(&error, wants_json, Some(context)),
    };
    observer.shutdown();
    (code, observer)
}

pub(crate) fn print_diagnostic_messages(diagnostics: &[Diagnostic]) -> Result<(), CommandError> {
    for diagnostic in diagnostics {
        checked_println!("{}", diagnostic.message);
    }
    Ok(())
}

pub(crate) fn forward_slashes(paths: &[std::path::PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|path| sc_composer::to_forward_slash(path))
        .collect()
}

pub(crate) fn print_json(
    context: Option<&config_context::CommandContext>,
    payload: impl Serialize,
    mut diagnostics: Vec<sc_composer::Diagnostic>,
) -> Result<(), CommandError> {
    if let Some(context) = context {
        diagnostics.extend(context.diagnostics.iter().cloned());
    }
    write_json_to(&mut std::io::stdout().lock(), payload, diagnostics)
}

fn write_json_to(
    writer: &mut impl std::io::Write,
    payload: impl Serialize,
    diagnostics: Vec<Diagnostic>,
) -> Result<(), CommandError> {
    let output = json_output::serialize(payload, diagnostics)
        .map_err(|error| CommandError::render_write(error.into()))?;
    writeln!(writer, "{output}")
        .and_then(|()| writer.flush())
        .map_err(|error| CommandError::render_write(error.into()))
}

fn print_json_error(
    context: Option<&config_context::CommandContext>,
    error: &CommandError,
    mut diagnostics: Vec<Diagnostic>,
) -> Result<(), CommandError> {
    if let Some(context) = context {
        diagnostics.extend(context.diagnostics.iter().cloned());
    }
    let mut causes = Vec::<String>::new();
    for cause in error.error.chain().skip(1) {
        let message = cause.to_string();
        if causes.last() != Some(&message) {
            causes.push(message);
        }
    }
    let hints = error
        .recovery_hints
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    let output = json_output::serialize_error(serde_json::json!({}), diagnostics, &causes, &hints)
        .map_err(|error| CommandError::render_write(error.into()))?;
    writeln!(std::io::stdout().lock(), "{output}")
        .map_err(|error| CommandError::render_write(error.into()))
}

fn report_error(
    error: &CommandError,
    wants_json: bool,
    context: Option<&config_context::CommandContext>,
) -> i32 {
    let mut diagnostics = error.diagnostics.clone();
    let is_escape = |diagnostic: &Diagnostic| {
        matches!(
            diagnostic.code,
            DiagnosticCode::ErrResolveEscape | DiagnosticCode::ErrIncludeEscape
        )
    };
    let escaped = diagnostics.iter().any(is_escape);
    let roots = context
        .map(|context| context.settings.root_report().join("\n"))
        .unwrap_or_default();
    if escaped && !roots.is_empty() {
        for diagnostic in diagnostics
            .iter_mut()
            .filter(|diagnostic| is_escape(diagnostic))
        {
            diagnostic.message.push_str("\nAllowed roots:\n");
            diagnostic.message.push_str(&roots);
        }
    }
    if wants_json {
        if let Err(print_error) = print_json_error(context, error, diagnostics) {
            eprintln!("{error}\n{print_error:#}");
            return print_error.exit_code;
        }
    } else {
        eprintln!("{error}");
        if escaped && !roots.is_empty() {
            eprintln!("Allowed roots:\n{roots}");
        }
    }
    error.exit_code
}

#[cfg(test)]
mod serialization_failure_regression {
    struct FailingPayload;
    impl serde::Serialize for FailingPayload {
        fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom(
                "controlled payload serialization failure",
            ))
        }
    }
    #[test]
    fn json_serialization_failure_is_an_error() {
        let error = super::print_json(None, FailingPayload, Vec::new()).unwrap_err();
        assert_eq!(
            error.exit_code,
            crate::exit_codes::VALIDATION_OR_RENDER_FAIL
        );
        assert_eq!(
            error.diagnostic_code,
            Some(sc_composer::DiagnosticCode::ErrRenderWrite)
        );
        assert!(error.error.downcast_ref::<serde_json::Error>().is_some());
    }
}

#[cfg(test)]
mod json_write_failure_tests {
    struct ClosedWriter;
    impl std::io::Write for ClosedWriter {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "controlled closed output",
            ))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn json_write_error_retains_code_exit_and_native_cause() {
        let error = super::write_json_to(
            &mut ClosedWriter,
            serde_json::json!({"ok":true}),
            Vec::new(),
        )
        .unwrap_err();
        assert_eq!(
            error.exit_code,
            crate::exit_codes::VALIDATION_OR_RENDER_FAIL
        );
        assert_eq!(
            error.diagnostic_code,
            Some(sc_composer::DiagnosticCode::ErrRenderWrite)
        );
        assert_eq!(
            error.error.downcast_ref::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::BrokenPipe
        );
    }
}
