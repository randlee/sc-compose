use std::path::PathBuf;

use sc_observability_types::{
    DiagnosticSummary, LoggingHealthReport, LoggingHealthState, QueryHealthReport,
    QueryHealthState, Timestamp, WriterState,
};
use serde::Serialize;

use super::json::{health_json_from_serialized, health_json_value};
use super::logger::build_logger_config;
use super::text::render_health_text_lines;

#[test]
fn build_logger_config_disables_console_sink_and_keeps_default_retention() {
    let config = build_logger_config(PathBuf::from("logs")).expect("logger config");

    assert!(!config.enable_console_sink);
    assert_eq!(config.log_root, PathBuf::from("logs"));
}

#[test]
fn health_json_value_nulls_unavailable_query_state() {
    let health = sample_health();
    let value = health_json_value(&health);

    assert!(value["query"].is_null());
    assert_eq!(value["active_log_path"], "logs/sc-compose.log.jsonl");
}

#[test]
fn unavailable_query_health_uses_diagnostic_envelope() {
    use sc_observability_types::{FileCount, MaintenanceHealthReport, MaintenanceWorkerState};
    let mut health = sample_health();
    health.maintenance = Some(MaintenanceHealthReport {
        state: MaintenanceWorkerState::Stopped,
        last_pass_at: None,
        rotated_files_total: FileCount::from_usize(0),
        pruned_files_total: FileCount::from_usize(0),
        last_error: None,
    });
    let value = crate::json_output::envelope(
        crate::commands::workspace::health_payload(&health),
        Vec::new(),
    )
    .unwrap();
    assert_eq!(
        value["schema_version"],
        sc_composer::DIAGNOSTIC_SCHEMA_VERSION
    );
    assert!(value["diagnostics"].is_array());
    assert!(value["payload"]["logging"]["query"].is_null());
    assert_eq!(
        value["payload"]["logging"]["maintenance"]["state"],
        "Stopped"
    );
}

#[test]
fn health_json_value_falls_back_when_serialization_fails() {
    #[derive(Clone, Copy)]
    struct FailingSerialize;

    impl Serialize for FailingSerialize {
        fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
        where
            S: serde::Serializer,
        {
            Err(serde::ser::Error::custom("boom"))
        }
    }

    let health = sample_health();
    let value = health_json_from_serialized(serde_json::to_value(FailingSerialize), &health);

    assert_eq!(value["state"], "Healthy");
    assert_eq!(value["active_log_path"], "logs/sc-compose.log.jsonl");
    let Some(serialization_error) = value["serialization_error"].as_str() else {
        panic!("serialization_error should be a string");
    };
    assert!(serialization_error.contains("boom"));
}

#[test]
fn default_log_root_reports_usage_error_when_current_dir_lookup_fails() {
    let result = crate::config::environment_with(|| Err(std::io::Error::other("cwd missing")));

    let Err(error) = result else {
        panic!("default_log_root_with should fail");
    };
    assert!(format!("{error}").contains("failed to determine current directory"));
}

#[test]
fn render_health_text_lines_formats_unavailable_sections_and_last_error() {
    let mut health = sample_health();
    health.last_error = Some(DiagnosticSummary {
        code: None,
        message: "flush failed".to_owned(),
        at: Timestamp::UNIX_EPOCH,
    });

    let lines = render_health_text_lines(&health);

    assert!(lines.iter().any(|line| line == "query_state: Unavailable"));
    assert!(
        lines
            .iter()
            .any(|line| line == "maintenance_state: unavailable")
    );
    assert!(lines.iter().any(|line| line == "sinks: none"));
    assert!(lines.iter().any(|line| line == "last_error: flush failed"));
}

fn sample_health() -> LoggingHealthReport {
    LoggingHealthReport {
        state: LoggingHealthState::Healthy,
        dropped_events_total: 0,
        flush_errors_total: 0,
        active_log_path: PathBuf::from("logs").join("sc-compose.log.jsonl"),
        sink_statuses: Vec::new(),
        queue_depth: 0,
        queue_capacity: 16,
        queue_high_water_mark: 0,
        queue_full_drops_total: 0,
        writer_state: WriterState::Running,
        last_writer_error: None,
        query: Some(QueryHealthReport {
            state: QueryHealthState::Unavailable,
            last_error: None,
        }),
        maintenance: None,
        last_error: None,
    }
}

#[test]
fn logger_build_failure_reports_usage_error_with_log_root() {
    let root = PathBuf::from("test-log-root");
    let mut config = build_logger_config(root.clone()).expect("logger config");
    config.enable_file_sink = false;
    let error = super::logger::build_logger_with_config(config, true)
        .err()
        .expect("building without sinks must fail");
    assert_eq!(error.exit_code, crate::exit_codes::USAGE_FAIL);
    assert!(error.to_string().contains("test-log-root"));
}

#[test]
fn logger_builder_failure_reports_usage_error_with_log_root() {
    for wants_json in [false, true] {
        let mut config =
            build_logger_config(PathBuf::from("builder-test-log-root")).expect("logger config");
        // The published logger rejects zero capacity inside Logger::builder,
        // before sink registration or build can run.
        config.queue_capacity = 0;
        let error = super::logger::build_logger_with_config(config, wants_json)
            .err()
            .expect("zero queue capacity must fail during builder creation");

        assert_eq!(error.exit_code, 3);
        assert!(error.to_string().contains("builder-test-log-root"));
        assert!(
            format!("{:#}", error.error)
                .contains("logger queue capacity must be greater than zero")
        );
    }
}
