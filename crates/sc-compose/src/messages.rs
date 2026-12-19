//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_error::fill`.

pub(crate) const FAILED_TO_DETERMINE: &str = "failed to determine {name}";
pub(crate) const FAILED_TO_CANONICALIZE: &str = "failed to canonicalize root {root}";
pub(crate) const INVALID_PASS_NUMBER: &str = "invalid pass number `{value}`: {error}";
pub(crate) const FAILED_TO_INITIALIZE: &str =
    "failed to initialize observability logger for log root {log_root}";
pub(crate) const ACTIVE_LOG_PATH: &str = "active_log_path: {path}";
pub(crate) const DROPPED_EVENTS_TOTAL: &str = "dropped_events_total: {count}";
pub(crate) const FLUSH_ERRORS_TOTAL: &str = "flush_errors_total: {count}";
pub(crate) const QUERY_STATE: &str = "query_state: {state}";
pub(crate) const MAINTENANCE_STATE: &str = "maintenance_state: {state}";
pub(crate) const LAST_ERROR: &str = "last_error: {message}";
pub(crate) const EPHEMERAL_REMOVED_WHEN: &str =
    "{text} (ephemeral: removed when this command exited)";
pub(crate) const FAILED_TO_READ: &str = "failed to read {label} file {path}";
pub(crate) const USE_A_VALID: &str = "use a valid {filter_name} variable name";
pub(crate) const FAILED_TO_CANONICALIZE_2: &str = "failed to canonicalize workspace root {root}";
