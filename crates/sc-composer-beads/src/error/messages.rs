//! Data only: message and recovery text chosen at run time. Templates name
//! their fields as `{field}` and are filled by `error::fill`.

/// Recovery when a graph plan failed local preflight and no command ran.
pub(crate) const APPLY_RECOVERY_LOCAL: &str =
    "correct the graph plan and retry; no graph write was attempted";
/// Recovery when a dry-run `bd` command failed.
pub(crate) const APPLY_RECOVERY_DRY_RUN: &str = "fix bd and retry; no graph write was attempted";
/// Recovery when a writing `bd` command failed.
pub(crate) const APPLY_RECOVERY_RERUN: &str =
    "fix bd and rerun the same command; earlier writes may have been applied";
/// Reconcile advice for an unconfirmed apply that names no ids.
pub(crate) const RECONCILE_NO_IDS: &str =
    "find the molecule with bd list and reconcile before pouring again";
/// Reconcile advice template for an unconfirmed apply that names ids.
pub(crate) const RECONCILE_IDS: &str = "reconcile with bd show {ids} before pouring again";
/// Recovery for a partial apply whose last write outcome is uncertain.
pub(crate) const PARTIAL_UNCERTAIN_RECOVERY: &str =
    "Reconcile the uncertain operation and rerun repour.";
/// Cause text when a process produced no diagnostic line.
pub(crate) const NO_DIAGNOSTIC: &str = "no diagnostic provided";
/// Identifier grammar rule of each `GraphIdField`, in declaration order.
pub(crate) const GRAPH_ID_FIELD_RULES: [&str; 7] = [
    "bead ids are non-empty and contain no whitespace or control characters",
    "ref is [A-Za-z0-9_-]{1,32}",
    "step is [A-Za-z0-9_]{1,64}; hyphens are forbidden",
    "digest is sha256: plus exactly 64 lowercase hex digits",
    "formula contains ASCII letters, digits, underscores, dots and hyphens; no leading dot/hyphen or consecutive dots",
    "dependency_type starts with an ASCII letter followed by ASCII letters, digits, underscores or hyphens",
    "parent bead id must be non-empty and contain no whitespace or control characters",
];
