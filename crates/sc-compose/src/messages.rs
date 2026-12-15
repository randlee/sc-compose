//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_composer::fill`.

pub(crate) const FAILED_TO_DETERMINE: &str = "failed to determine {0}";
pub(crate) const FAILED_TO_CANONICALIZE: &str = "failed to canonicalize root {0}";
pub(crate) const INVALID_PASS_NUMBER: &str = "invalid pass number `{0}`: {1}";
pub(crate) const FAILED_TO_INITIALIZE: &str =
    "failed to initialize observability logger for log root {0}";
pub(crate) const ACTIVE_LOG_PATH: &str = "active_log_path: {0}";
pub(crate) const DROPPED_EVENTS_TOTAL: &str = "dropped_events_total: {0}";
pub(crate) const FLUSH_ERRORS_TOTAL: &str = "flush_errors_total: {0}";
pub(crate) const QUERY_STATE: &str = "query_state: {0}";
pub(crate) const MAINTENANCE_STATE: &str = "maintenance_state: {0}";
pub(crate) const LAST_ERROR: &str = "last_error: {0}";
pub(crate) const EPHEMERAL_REMOVED_WHEN: &str = "{0} (ephemeral: removed when this command exited)";
pub(crate) const FAILED_TO_READ: &str = "failed to read {0} file {1}";
pub(crate) const USE_A_VALID: &str = "use a valid {0} variable name";
pub(crate) const FAILED_TO_CANONICALIZE_2: &str = "failed to canonicalize workspace root {0}";
