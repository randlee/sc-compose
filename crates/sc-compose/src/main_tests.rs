use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::anyhow;
use sc_composer::DiagnosticCode;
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
    let mut observer = test_observer("command-success");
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
    let mut observer = test_observer("command-nonzero");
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
    let mut observer = test_observer("command-failure");
    let result = observe_command(&mut observer, "render", true, |_observer| {
        Err(CommandError::usage_with_code(
            anyhow!("boom"),
            DiagnosticCode::ErrRenderStdinDoubleRead,
        ))
    });
    let _ = result.unwrap_err();
    let events = command_events(&mut observer);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["action"], "started");
    assert_eq!(events[1]["action"], "failed");
    assert_eq!(events[0]["fields"]["json_output"], true);
    assert_eq!(events[1]["fields"]["exit_code"], exit_codes::USAGE_FAIL);
    assert_eq!(events[1]["outcome"], "failure");
    assert_eq!(
        events[1]["fields"]["diagnostic_code"],
        "ERR_RENDER_STDIN_DOUBLE_READ"
    );
}

#[test]
fn unavailable_health_projection_is_driven_by_explicit_shutdown() {
    let mut observer = test_observer("health-unavailable-projection");
    observer.shutdown();
    let value = crate::observability::health_json_value(&observer.health());
    assert!(value["query"].is_null());
    assert_eq!(value["maintenance"]["state"], "Stopped");
}

#[test]
fn build_logger_disables_console_sink_for_json_output() {
    let logger = build_logger_for_root(temp_root("logger-json"), true).expect("logger");
    let health = logger.health();
    assert_eq!(health.sink_statuses.len(), 1);
    assert_eq!(health.sink_statuses[0].name.as_str(), "jsonl-file");
}

#[test]
fn build_logger_enables_console_sink_for_text_output() {
    let logger = build_logger_for_root(temp_root("logger-text"), false).expect("logger");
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
    let logger = build_logger_for_root(temp_root("logger-maintenance"), false).expect("logger");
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
    let logger = build_logger_for_root(temp_root("logger-shutdown"), false).expect("logger");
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
    let code = super::run_cli_with_logger(cli, |_log_root, _wants_json| {
        Err(CommandError::usage(anyhow!("logger startup failed")))
    });

    assert_eq!(code, exit_codes::USAGE_FAIL);
}

#[test]
fn cli_runner_reports_text_and_json_command_errors() {
    let text_cli = crate::cli::parse_cli_from(["sc-compose", "resolve", "--mode", "file"])
        .expect("test CLI arguments");
    let text_observer = test_observer("runner-text-error");
    let (text_code, text_observer) = super::run_cli_with_observer(text_cli, false, text_observer);
    assert_eq!(text_code, exit_codes::USAGE_FAIL);
    assert_observer_is_stopped(&text_observer);

    let json_cli =
        crate::cli::parse_cli_from(["sc-compose", "resolve", "--mode", "file", "--json"])
            .expect("test CLI arguments");
    let json_observer = test_observer("runner-json-error");
    let (json_code, json_observer) = super::run_cli_with_observer(json_cli, true, json_observer);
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
        root.to_str().expect("UTF-8 temp root"),
        "--dry-run",
    ])
    .expect("test CLI arguments");
    let observer = test_observer("runner-success");
    let (code, observer) = super::run_cli_with_observer(cli, false, observer);

    assert_eq!(code, exit_codes::SUCCESS);
    assert_observer_is_stopped(&observer);
}

fn test_observer(label: &str) -> CliObserver {
    CliObserver::new(build_logger_for_root(temp_root(label), false).expect("test logger"))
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

fn temp_root(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("sc-compose-{label}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&root).expect("create temp root");
    root
}
