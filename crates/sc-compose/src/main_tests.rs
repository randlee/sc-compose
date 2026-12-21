use std::fs;

use sc_observability_types::{MaintenanceWorkerState, QueryHealthState};

use crate::CommandError;
use crate::commands::dispatch::observe_command;
use crate::exit_codes;
use crate::observability::build_logger_for_root;
use crate::observer_impl::CliObserver;

fn command_events(observer: &mut CliObserver) -> Vec<serde_json::Value> {
    observer.shutdown();
    fs::read_to_string(observer.health().active_log_path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|event| event["target"] == "compose.command")
        .collect()
}

#[test]
fn observe_command_emits_start_and_end_for_success() {
    let (_root_guard, mut observer) = test_observer("command-success");
    let result = observe_command(&mut observer, "render", false, |_observer| Ok(0));
    assert_eq!(result.unwrap(), 0);
    let events = command_events(&mut observer);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["action"], "started");
    assert_eq!(events[1]["action"], "completed");
    assert_eq!(events[0]["fields"]["command"], "render");
    assert_eq!(events[0]["fields"]["json_output"], false);
    assert_eq!(events[1]["fields"]["exit_code"], 0);
    assert_eq!(events[1]["outcome"], "success");
}

#[test]
fn observe_command_treats_successful_nonzero_exit_as_success() {
    let (_root_guard, mut observer) = test_observer("command-nonzero");
    let result = observe_command(&mut observer, "validate", true, |_observer| Ok(2));
    assert_eq!(result.unwrap(), 2);
    let events = command_events(&mut observer);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["action"], "started");
    assert_eq!(events[1]["action"], "completed");
    assert_eq!(events[1]["fields"]["exit_code"], 2);
    assert_eq!(events[1]["outcome"], "success");
}

#[test]
fn observe_command_emits_start_and_end_for_failure() {
    let (_root_guard, mut observer) = test_observer("command-failure");
    let result = observe_command(&mut observer, "render", true, |_observer| {
        Err(CommandError::new(sc_composer::codes::err_config_parse(
            "boom",
        )))
    });
    let _ = result.unwrap_err();
    let events = command_events(&mut observer);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["action"], "started");
    assert_eq!(events[1]["action"], "failed");
    assert_eq!(events[0]["fields"]["json_output"], true);
    assert_eq!(events[1]["fields"]["exit_code"], exit_codes::USAGE_FAIL);
    assert_eq!(events[1]["outcome"], "failure");
    assert_eq!(events[1]["fields"]["diagnostic_code"], "ERR_CONFIG_PARSE");
}

#[test]
fn unavailable_health_projection_is_driven_by_explicit_shutdown() {
    let (_root_guard, mut observer) = test_observer("health-unavailable-projection");
    observer.shutdown();
    let health = observer.health();
    let value = crate::observability::health_json_value(&health).unwrap();
    assert!(value["query"].is_null());
    assert_eq!(value["maintenance"]["state"], "Stopped");
}

#[test]
fn build_logger_disables_console_sink_for_json_output() {
    let root = temp_root("logger-json");
    let logger = build_logger_for_root(root.path().to_path_buf(), true).expect("logger");
    let health = logger.health();
    assert_eq!(health.sink_statuses.len(), 1);
    assert_eq!(health.sink_statuses[0].name.as_str(), "jsonl-file");
}

#[test]
fn build_logger_enables_console_sink_for_text_output() {
    let root = temp_root("logger-text");
    let logger = build_logger_for_root(root.path().to_path_buf(), false).expect("logger");
    let health = logger.health();
    assert_eq!(health.sink_statuses.len(), 2);
    assert!(
        health
            .sink_statuses
            .iter()
            .any(|sink| sink.name.as_str() == "console")
    );
}

#[test]
fn build_logger_enables_retained_log_maintenance_by_default() {
    let root = temp_root("logger-maintenance");
    let logger = build_logger_for_root(root.path().to_path_buf(), false).expect("logger");
    let health = logger.health();
    assert_eq!(
        health
            .maintenance
            .expect("maintenance health present")
            .state,
        MaintenanceWorkerState::Running
    );
}

#[test]
fn shutdown_marks_query_health_unavailable() {
    let root = temp_root("logger-shutdown");
    let logger = build_logger_for_root(root.path().to_path_buf(), false).expect("logger");
    let mut observer = crate::observer_impl::CliObserver::new(logger);
    assert_eq!(
        observer.health().query.expect("query health present").state,
        QueryHealthState::Healthy
    );
    assert_eq!(
        observer
            .health()
            .maintenance
            .expect("maintenance health present")
            .state,
        MaintenanceWorkerState::Running
    );
    observer.shutdown();
    assert_eq!(
        observer.health().query.expect("query health present").state,
        QueryHealthState::Unavailable
    );
    assert_eq!(
        observer
            .health()
            .maintenance
            .expect("maintenance health present")
            .state,
        MaintenanceWorkerState::Stopped
    );
}

#[test]
fn cli_runner_preserves_logger_startup_failure_code() {
    let cli = crate::cli::parse_cli_from(["sc-compose", "resolve", "--mode", "file"])
        .expect("test CLI arguments");
    let code = super::run_cli_with_logger(&cli, |_log_root, _wants_json| {
        Err(CommandError::new(sc_error::Error::usage(
            "logger startup failed",
        )))
    });

    assert_eq!(code, exit_codes::USAGE_FAIL);
}

#[test]
fn cli_runner_reports_text_and_json_command_errors() {
    let text_cli = crate::cli::parse_cli_from(["sc-compose", "resolve", "--mode", "file"])
        .expect("test CLI arguments");
    let (_text_guard, text_observer) = test_observer("runner-text-error");
    let (text_code, text_observer) = super::run_cli_with_observer(&text_cli, text_observer);
    assert_eq!(text_code, exit_codes::USAGE_FAIL);
    assert_observer_is_stopped(&text_observer);

    let json_cli =
        crate::cli::parse_cli_from(["sc-compose", "resolve", "--mode", "file", "--json"])
            .expect("test CLI arguments");
    let (_json_guard, json_observer) = test_observer("runner-json-error");
    let (json_code, json_observer) = super::run_cli_with_observer(&json_cli, json_observer);
    assert_eq!(json_code, exit_codes::USAGE_FAIL);
    assert_observer_is_stopped(&json_observer);
}

#[test]
fn cli_runner_shutdown_precedes_returning_success_code() {
    let root = temp_root("runner-success");
    let cli = crate::cli::parse_cli_from([
        "sc-compose",
        "init",
        "--root",
        root.path().to_str().expect("UTF-8 temp root"),
        "--dry-run",
    ])
    .expect("test CLI arguments");
    let (_observer_guard, observer) = test_observer("runner-success");
    let (code, observer) = super::run_cli_with_observer(&cli, observer);

    assert_eq!(code, exit_codes::SUCCESS);
    assert_observer_is_stopped(&observer);
}

fn test_observer(label: &str) -> (tempfile::TempDir, CliObserver) {
    let root = temp_root(label);
    let observer = CliObserver::new(
        build_logger_for_root(root.path().to_path_buf(), false).expect("test logger"),
    );
    (root, observer)
}

fn assert_observer_is_stopped(observer: &CliObserver) {
    assert_eq!(
        observer
            .health()
            .maintenance
            .expect("maintenance health present")
            .state,
        MaintenanceWorkerState::Stopped
    );
}

fn temp_root(label: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(label)
        .tempdir()
        .expect("create temp root")
}

#[cfg(test)]
mod json_output_tests {
    use sc_composer::{Diagnostic, DiagnosticSeverity};

    #[test]
    fn error_documents_preserve_empty_fields_and_raw_bytes() {
        let native = sc_composer::codes::err_config_parse("bad config");
        let expected = native.to_json();
        let mut output = Vec::new();
        crate::print_json_error(&mut output, None, &crate::CommandError::new(native)).unwrap();
        let envelope: sc_composer::DiagnosticEnvelope<
            serde_json::Value,
            Box<serde_json::value::RawValue>,
        > = serde_json::from_slice(&output).unwrap();
        assert_eq!(envelope.diagnostics[0].get(), expected);
        let document: serde_json::Value =
            serde_json::from_str(envelope.diagnostics[0].get()).unwrap();
        assert_eq!(document["details"], serde_json::json!({}));
        assert_eq!(document["cause"], serde_json::json!([]));
        assert!(!document["hints"].as_array().unwrap().is_empty());
    }

    #[test]
    fn error_document_precedes_context_warnings_without_changing_them() {
        let warning = Diagnostic::new(
            DiagnosticSeverity::Warning,
            sc_compose_config::codes::WARN_CONFIG_UNKNOWN_KEY,
            "unknown config key",
        );
        let context = crate::config_context::CommandContext {
            json: true,
            passes: Vec::new(),
            settings: sc_compose_config::Settings::builtin(std::path::Path::new("."), &[]),
            enforced_root: std::path::PathBuf::new(),
            diagnostics: vec![warning.clone()],
            prepared_bead: std::cell::RefCell::new(None),
        };
        let native = sc_composer::codes::err_config_parse("bad config")
            .with_source(std::io::Error::other("source failure"))
            .with_hint("inspect config");
        let expected = native.to_json();
        let mut output = Vec::new();
        crate::print_json_error(
            &mut output,
            Some(&context),
            &crate::CommandError::new(native),
        )
        .unwrap();
        let envelope: sc_composer::DiagnosticEnvelope<
            serde_json::Value,
            Box<serde_json::value::RawValue>,
        > = serde_json::from_slice(&output).unwrap();
        assert_eq!(envelope.diagnostics[0].get(), expected);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(envelope.diagnostics[1].get()).unwrap(),
            serde_json::to_value(warning).unwrap()
        );
        let document: serde_json::Value =
            serde_json::from_str(envelope.diagnostics[0].get()).unwrap();
        assert_eq!(document["cause"][0]["message"], "source failure");
        assert_eq!(document["hints"][0], "inspect config");
    }

    #[test]
    fn error_document_is_complete_on_the_cli() {
        let native = sc_error::conformance::full_failure();
        let expected = native.to_json();
        let mut output = Vec::new();
        crate::print_json_error(&mut output, None, &crate::CommandError::new(native)).unwrap();
        let envelope: sc_composer::DiagnosticEnvelope<
            serde_json::Value,
            Box<serde_json::value::RawValue>,
        > = serde_json::from_slice(&output).unwrap();
        let document = envelope.diagnostics[0].get();
        sc_error::conformance::assert_complete(document).unwrap();
        sc_error::conformance::assert_equal(document, &expected);
    }

    #[test]
    fn cli_document_is_byte_equal_to_to_json() {
        let native = sc_error::Error::argument("name", "a Unicode name", "bad\nname")
            .with_field("path", "quoted\"/雪")
            .with_hint("choose a name");
        let expected = native.to_json();
        let mut output = Vec::new();
        crate::print_json_error(&mut output, None, &crate::CommandError::new(native)).unwrap();
        let envelope: sc_composer::DiagnosticEnvelope<
            serde_json::Value,
            Box<serde_json::value::RawValue>,
        > = serde_json::from_slice(&output).unwrap();
        sc_error::conformance::assert_equal(envelope.diagnostics[0].get(), &expected);
    }
}

#[test]
fn panic_in_a_command_prints_the_internal_document_and_exits_2() {
    for json in [false, true] {
        let args = if json {
            vec!["sc-compose", "resolve", "--json"]
        } else {
            vec!["sc-compose", "resolve"]
        };
        let cli = crate::cli::parse_cli_from(args).unwrap();
        let mut output = Vec::new();
        let code = crate::run_guarded_with_report(
            &cli,
            |_, _| panic!("controlled boundary panic"),
            |error, wants_json| {
                assert_eq!(wants_json, json);
                assert_eq!(error.error.code(), sc_error::standard::ERR_INTERNAL);
                if wants_json {
                    crate::print_json_error(&mut output, None, error).unwrap();
                } else {
                    use std::io::Write as _;
                    write!(&mut output, "{error}").unwrap();
                }
                error.exit_code
            },
        );
        assert_eq!(code, crate::exit_codes::VALIDATION_OR_RENDER_FAIL);
        if json {
            let document: serde_json::Value = serde_json::from_slice(&output).unwrap();
            assert_eq!(document["diagnostics"][0]["code"], "ERR_INTERNAL");
            assert!(
                document["diagnostics"][0]["message"]
                    .as_str()
                    .unwrap()
                    .contains("controlled boundary panic")
            );
        } else {
            assert_eq!(
                String::from_utf8(output).unwrap(),
                format!(
                    "ERR_INTERNAL: internal error: controlled boundary panic\nrecovery: {}",
                    sc_error::standard::ERR_INTERNAL.hint()
                )
            );
        }
    }
}
