#[cfg(test)]
#[path = "../../test-support/catalog_json.rs"]
pub mod catalog_json;

#[cfg(test)]
#[path = "../../test-support/bounded_command.rs"]
mod bounded_command;

mod messages;
mod messages_tests;

mod cli;
mod cli_reference;
mod command_error;
mod commands;
mod config_context;
mod exit_codes;
mod help_topics;
#[cfg(test)]
mod main_tests;
mod observability;
mod observer_impl;
mod render_request;

use mimalloc::MiMalloc;
use sc_composer::Diagnostic;
use serde::Serialize;
use std::io::Write as _;

use crate::cli::{Cli, CliError, parse_cli_from, wants_json};
pub(crate) use crate::command_error::CommandError;
use sc_observability::v2::Logger;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() {
    let raw_args = std::env::args_os().collect::<Vec<_>>();
    let wants_json = wants_json(&raw_args);
    if wants_json {
        std::panic::set_hook(Box::new(|_| {}));
    }
    let code = match parse_cli_from(raw_args) {
        Ok(cli) => run_guarded(&cli, observability::build_logger_for_root),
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
    result.and_then(|()| stdout.flush()).map_err(|error| {
        CommandError::new(
            sc_error::Error::from_code(
                sc_composer::codes::ERR_RENDER_WRITE,
                "failed to write stdout",
            )
            .with_source(error),
        )
    })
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
    ($($arg:tt)*) => {{
        $crate::write_stdout(format_args!($($arg)*), false)?;
    }};
}

fn report_cli_parse_error(error: &CliError, wants_json: bool) -> i32 {
    if let CliError::Clap(clap_error) = error
        && CommandError::is_display(clap_error)
    {
        return match print_rendered(&clap_error.render().to_string(), clap_error.use_stderr()) {
            Ok(()) => clap_error.exit_code(),
            Err(write_error) => {
                eprintln!("{write_error}");
                write_error.exit_code
            }
        };
    }
    report_error(&CommandError::parse(error), wants_json, None)
}

pub(crate) fn run_guarded<F>(cli: &Cli, build_logger: F) -> i32
where
    F: FnOnce(std::path::PathBuf, bool) -> Result<Logger, CommandError>,
{
    run_guarded_with_report(cli, build_logger, |error, json| {
        report_error(error, json, None)
    })
}

fn run_guarded_with_report<F>(
    cli: &Cli,
    build_logger: F,
    report: impl FnOnce(&CommandError, bool) -> i32,
) -> i32
where
    F: FnOnce(std::path::PathBuf, bool) -> Result<Logger, CommandError>,
{
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_cli_with_logger(cli, build_logger)
    }))
    .unwrap_or_else(|payload| {
        report(
            &CommandError::new(sc_error::Error::from_panic(payload.as_ref())),
            cli.json,
        )
    })
}

fn run_cli_with_logger<F>(cli: &Cli, build_logger: F) -> i32
where
    F: FnOnce(std::path::PathBuf, bool) -> Result<Logger, CommandError>,
{
    let wants_json = cli.json;
    let context = match config_context::CommandContext::load(cli) {
        Ok(context) => context,
        Err(error) => {
            return report_error(&CommandError::new(error), wants_json, None);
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
    let (code, _observer) =
        run_cli_with_observer_and_context(cli, observer_impl::CliObserver::new(logger), &context);
    code
}

#[cfg(test)]
fn run_cli_with_observer(
    cli: &Cli,
    observer: observer_impl::CliObserver,
) -> (i32, observer_impl::CliObserver) {
    let context = config_context::CommandContext::load(cli).expect("test configuration");
    run_cli_with_observer_and_context(cli, observer, &context)
}

fn run_cli_with_observer_and_context(
    cli: &Cli,
    mut observer: observer_impl::CliObserver,
    context: &config_context::CommandContext,
) -> (i32, observer_impl::CliObserver) {
    let code = match commands::dispatch::run(cli, &mut observer, context) {
        Ok(code) => code,
        Err(error) => report_error(&error, context.json, Some(context)),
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

pub(crate) fn print_json(
    context: Option<&config_context::CommandContext>,
    payload: impl Serialize,
    mut diagnostics: Vec<sc_composer::Diagnostic>,
) -> Result<(), CommandError> {
    with_context(context, &mut diagnostics);
    write_json_to(&mut std::io::stdout().lock(), payload, diagnostics)
}

fn with_context(
    context: Option<&config_context::CommandContext>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(context) = context {
        diagnostics.extend(context.diagnostics.iter().cloned());
    }
}

fn write_json_to<D: Serialize>(
    writer: &mut impl std::io::Write,
    payload: impl Serialize,
    diagnostics: Vec<D>,
) -> Result<(), CommandError> {
    let output =
        serde_json::to_string_pretty(&sc_composer::DiagnosticEnvelope::new(payload, diagnostics))
            .map_err(|error| {
            CommandError::new(
                sc_error::Error::from_code(
                    sc_composer::codes::ERR_RENDER_WRITE,
                    "failed to write JSON output",
                )
                .with_source(error),
            )
        })?;
    writeln!(writer, "{output}")
        .and_then(|()| writer.flush())
        .map_err(|error| {
            CommandError::new(
                sc_error::Error::from_code(
                    sc_composer::codes::ERR_RENDER_WRITE,
                    "failed to write JSON output",
                )
                .with_source(error),
            )
        })
}

fn print_json_error(
    writer: &mut impl std::io::Write,
    context: Option<&config_context::CommandContext>,
    error: &CommandError,
) -> Result<(), CommandError> {
    let raw =
        serde_json::value::RawValue::from_string(error.error.to_json()).map_err(|source| {
            CommandError::new(
                sc_composer::codes::err_render_write("failed to encode error document")
                    .with_source(source),
            )
        })?;
    let mut diagnostics = vec![raw];
    if let Some(context) = context {
        for warning in &context.diagnostics {
            diagnostics.push(serde_json::value::to_raw_value(warning).map_err(|source| {
                CommandError::new(
                    sc_composer::codes::err_render_write("failed to encode configuration warning")
                        .with_source(source),
                )
            })?);
        }
    }
    write_json_to(writer, serde_json::json!({}), diagnostics)
}

fn report_error(
    error: &CommandError,
    wants_json: bool,
    context: Option<&config_context::CommandContext>,
) -> i32 {
    let escaped = error.show_allowed_roots
        && [
            sc_composer::codes::ERR_RESOLVE_ESCAPE,
            sc_composer::codes::ERR_INCLUDE_ESCAPE,
        ]
        .contains(&error.error.code());
    let roots = context
        .map(|context| {
            context
                .settings
                .root_report_for(&context.enforced_root)
                .join("\n")
        })
        .unwrap_or_default();
    let mut json_error = error.clone();
    if escaped && !roots.is_empty() {
        json_error.error = json_error.error.with_message(format!(
            "{}\nAllowed roots:\n{roots}",
            error.error.message()
        ));
    }
    if wants_json {
        if let Err(print_error) =
            print_json_error(&mut std::io::stdout().lock(), context, &json_error)
        {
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
        assert_eq!(error.error.code(), sc_composer::codes::ERR_RENDER_WRITE);
        assert!(
            std::error::Error::source(&error.error)
                .unwrap()
                .downcast_ref::<serde_json::Error>()
                .is_some()
        );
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
            Vec::<sc_composer::Diagnostic>::new(),
        )
        .unwrap_err();
        assert_eq!(
            error.exit_code,
            crate::exit_codes::VALIDATION_OR_RENDER_FAIL
        );
        assert_eq!(error.error.code(), sc_composer::codes::ERR_RENDER_WRITE);
        assert_eq!(
            std::error::Error::source(&error.error)
                .unwrap()
                .downcast_ref::<std::io::Error>()
                .unwrap()
                .kind(),
            std::io::ErrorKind::BrokenPipe
        );
    }
}

#[cfg(test)]
mod catalog_overlay_tests {
    use crate::catalog_json::{CLASS_OVERRIDDEN, assert_snapshot, errors_path, overlay_value};

    fn source_files(root: &std::path::Path, paths: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                source_files(&path, paths);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                paths.push(path);
            }
        }
    }

    #[test]
    fn committed_cli_overlay_matches_the_class_table() {
        let codes: Vec<_> = sc_composer::codes::ALL
            .iter()
            .chain(sc_composer_beads::codes::ALL)
            .chain(sc_compose_config::codes::ALL)
            .chain(sc_error::standard::ALL)
            .collect();
        for wire in CLASS_OVERRIDDEN {
            assert!(
                codes.iter().any(|code| code.wire() == *wire),
                "unknown omitted wire {wire}"
            );
        }
        let entries: Vec<_> = codes
            .iter()
            .filter(|code| !CLASS_OVERRIDDEN.contains(&code.wire()))
            .map(|code| {
                let status = crate::exit_codes::CLASS_EXIT
                    .iter()
                    .find_map(|(class, status)| (*class == code.class()).then_some(*status))
                    .unwrap_or(crate::exit_codes::VALIDATION_OR_RENDER_FAIL);
                (code.wire(), serde_json::json!(status))
            })
            .collect();
        assert_snapshot(
            &errors_path(env!("CARGO_MANIFEST_DIR"), "sc-compose.cli.overlay.json"),
            &overlay_value("sc-compose", "exit_status", &entries, CLASS_OVERRIDDEN),
        );
        let mut paths = Vec::new();
        source_files(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sc-composer/src"),
            &mut paths,
        );
        paths.sort();
        let sites: usize = paths
            .iter()
            .map(|path| {
                let source = std::fs::read_to_string(path).unwrap();
                source
                    .split("#[cfg(test)]")
                    .next()
                    .unwrap()
                    .matches(".with_class(")
                    .count()
            })
            .sum();
        assert_eq!(
            sites, 6,
            "reconcile CLASS_OVERRIDDEN with composer-sites.md section 2"
        );
    }
}
