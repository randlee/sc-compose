//! Every message template renders the text its former `format!` produced.

#[cfg(test)]
mod tests {
    use std::fmt::Display;

    use crate::messages as m;

    /// `(template, sample arguments, text the former format! produced)`.
    #[rustfmt::skip]
    const ROWS: &[(&str, &[&str], &str)] = &[
        (m::FAILED_TO_DETERMINE, &["<name>"], "failed to determine <name>"),
        (m::FAILED_TO_CANONICALIZE, &["<root>"], "failed to canonicalize root <root>"),
        (m::INVALID_PASS_NUMBER, &["<value>", "<error>"], "invalid pass number `<value>`: <error>"),
        (m::FAILED_TO_INITIALIZE, &["<config>"], "failed to initialize observability logger for log root <config>"),
        (m::ACTIVE_LOG_PATH, &["<to_forward_slash>"], "active_log_path: <to_forward_slash>"),
        (m::DROPPED_EVENTS_TOTAL, &["<health>"], "dropped_events_total: <health>"),
        (m::FLUSH_ERRORS_TOTAL, &["<health>"], "flush_errors_total: <health>"),
        (m::QUERY_STATE, &["<query_state_text>"], "query_state: <query_state_text>"),
        (m::MAINTENANCE_STATE, &["<maintenance_state_text>"], "maintenance_state: <maintenance_state_text>"),
        (m::LAST_ERROR, &["<last_error>"], "last_error: <last_error>"),
        (m::EPHEMERAL_REMOVED_WHEN, &["<text>"], "<text> (ephemeral: removed when this command exited)"),
        (m::FAILED_TO_READ, &["<label>", "<path>"], "failed to read <label> file <path>"),
        (m::USE_A_VALID, &["<filter_name>"], "use a valid <filter_name> variable name"),
        (m::FAILED_TO_CANONICALIZE_2, &["<args>"], "failed to canonicalize workspace root <args>"),
    ];

    #[test]
    fn templates_render_their_former_format_output() {
        for (template, args, expected) in ROWS {
            let args: Vec<&dyn Display> = args.iter().map(|arg| arg as &dyn Display).collect();
            let rendered = sc_error::fill(template, &args);
            assert_eq!(rendered, *expected);
            assert!(!rendered.contains('{'), "{rendered}");
        }
    }
}
