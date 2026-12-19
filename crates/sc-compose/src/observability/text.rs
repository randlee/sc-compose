use crate::messages::{
    ACTIVE_LOG_PATH, DROPPED_EVENTS_TOTAL, FLUSH_ERRORS_TOTAL, LAST_ERROR, MAINTENANCE_STATE,
    QUERY_STATE,
};
use sc_observability::LoggingHealthReport;

use sc_composer::to_forward_slash;

pub(crate) fn print_observability_health(
    health: &LoggingHealthReport,
) -> Result<(), crate::CommandError> {
    for line in render_health_text_lines(health) {
        crate::checked_println!("{line}");
    }
    Ok(())
}

pub(super) fn render_health_text_lines(health: &LoggingHealthReport) -> Vec<String> {
    let mut lines = vec![
        format!("state: {:?}", health.state),
        sc_composer::fill(
            ACTIVE_LOG_PATH,
            &[&to_forward_slash(&health.active_log_path)],
        ),
        sc_composer::fill(DROPPED_EVENTS_TOTAL, &[&health.dropped_events_total]),
        sc_composer::fill(FLUSH_ERRORS_TOTAL, &[&health.flush_errors_total]),
        sc_composer::fill(QUERY_STATE, &[&query_state_text(health)]),
        sc_composer::fill(MAINTENANCE_STATE, &[&maintenance_state_text(health)]),
    ];

    if health.sink_statuses.is_empty() {
        lines.push("sinks: none".to_owned());
    } else {
        lines.extend(
            health
                .sink_statuses
                .iter()
                .map(|sink| format!("sink {}: {:?}", sink.name, sink.state)),
        );
    }

    if let Some(last_error) = &health.last_error {
        lines.push(sc_composer::fill(LAST_ERROR, &[&last_error.message]));
    }

    lines
}

fn query_state_text(health: &LoggingHealthReport) -> String {
    match &health.query {
        Some(query) => format!("{:?}", query.state),
        None => "unavailable".to_owned(),
    }
}

fn maintenance_state_text(health: &LoggingHealthReport) -> String {
    match &health.maintenance {
        Some(maintenance) => format!("{:?}", maintenance.state),
        None => "unavailable".to_owned(),
    }
}
