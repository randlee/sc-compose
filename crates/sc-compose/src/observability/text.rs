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
        msg!(ACTIVE_LOG_PATH, to_forward_slash(&health.active_log_path)),
        msg!(DROPPED_EVENTS_TOTAL, health.dropped_events_total),
        msg!(FLUSH_ERRORS_TOTAL, health.flush_errors_total),
        msg!(QUERY_STATE, query_state_text(health)),
        msg!(MAINTENANCE_STATE, maintenance_state_text(health)),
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
        lines.push(msg!(LAST_ERROR, last_error.message));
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
