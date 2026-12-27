//! Data only: message and recovery text chosen at run time. Templates name
//! their fields using formatter arguments.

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
/// Recovery for a partial apply whose writes are all confirmed.
pub(crate) const PARTIAL_RECOVERY: &str =
    "Fix bd and rerun repour to complete the remaining changes.";
/// Fallback label when a partial create failed before a command was recorded.
pub(crate) const APPLY_CREATE_STEP: &str = "create graph";
/// Shape rule for attach requests without a parent.
pub(crate) const ATTACH_PARENT_REQUIRED: &str = "attach requires parent";
/// Shape rule for attach requests without a reference.
pub(crate) const ATTACH_REF_REQUIRED: &str = "attach requires ref";
/// Shape rule for bd-owned attach variable substitution.
pub(crate) const ATTACH_VARIABLES_FORBIDDEN: &str = "attach forbids bead_variables";
/// Shape rule for repour requests without their root.
pub(crate) const REPOUR_PARENT_REQUIRED: &str =
    "repour requires parent; pass --root with the bead id or set parent in the request";
/// Shape rule for bd-owned repour variable substitution.
pub(crate) const REPOUR_VARIABLES_FORBIDDEN: &str = "repour forbids bead_variables";
/// Shape rule for non-attach requests carrying a parent.
pub(crate) const NON_ATTACH_PARENT_FORBIDDEN: &str = "non-attach operations forbid parent";
/// Shape rule for non-attach requests carrying a ref.
pub(crate) const NON_ATTACH_REF_FORBIDDEN: &str = "non-attach operations forbid ref";
/// Shape rule for render and validate requests carrying relations.
pub(crate) const RENDER_RELATIONS_FORBIDDEN: &str = "render and validate forbid relations";
/// Output path must have a parent and file name.
pub(crate) const OUTPUT_PARENT_AND_NAME_REQUIRED: &str =
    "an existing parent directory and file name are required";
/// Output parent could not be resolved.
pub(crate) const OUTPUT_PARENT_UNRESOLVABLE: &str = "parent directory must be resolvable";
/// Output parent is absent; formatter placeholders are parent then output.
pub(crate) const OUTPUT_PARENT_MISSING: &str =
    "parent directory `{parent}` for `{path}` must exist";
/// Output parent exists but is not a directory.
pub(crate) const OUTPUT_PARENT_NOT_DIRECTORY: &str = "parent `{parent}` must be a directory";
/// Output path must include a file name.
pub(crate) const OUTPUT_NAME_REQUIRED: &str = "path must include a file name";
/// Direct formula operations supported by this adapter.
pub(crate) const DIRECT_OPERATION_UNSUPPORTED: &str =
    "a direct formula is supported only by bead pour and bead repour";
/// Direct repour requires a root.
pub(crate) const DIRECT_REPOUR_ROOT_REQUIRED: &str = "repour requires --root";
/// Cause text when a process produced no diagnostic line.
pub(crate) const NO_DIAGNOSTIC: &str = "no diagnostic provided";
/// Identifier grammar rule of each `GraphIdField`, in declaration order.
pub(crate) const GRAPH_ID_FIELD_RULES: [&str; 7] = [
    "bead ids are non-empty and contain no whitespace or control characters",
    "ref is [A-Za-z0-9_-]{1,32}",
    "step is [A-Za-z0-9_]{1,64}; hyphens are forbidden",
    "digest is sha256: plus exactly 64 lowercase hex digits",
    "formula contains ASCII letters, digits, underscores, dots and hyphens; no leading dot/hyphen or consecutive dots; an operand that is not an existing file or a registry formula is read as a formula name, so check the path too",
    "dependency_type starts with an ASCII letter followed by ASCII letters, digits, underscores or hyphens",
    "parent bead id must be non-empty and contain no whitespace or control characters",
];
/// Refusal of a graph revision under a non-repour operation.
pub(crate) const GRAPH_REVISION_OPERATION: &str =
    "graph revision requires pour, preview_pour, repour, or preview_repour";
/// Unconfirmed apply whose read-back still differs from the plan.
pub(crate) const READBACK_DIFFERS: &str = "read-back still differs from the plan after apply";
/// `bd show` row lacking a valid id.
pub(crate) const SHOW_ROW_NO_ID: &str = "bd show returned a row without a valid id";
/// `bd show` row with an unexpected or duplicate id.
pub(crate) const SHOW_UNEXPECTED_ID: &str = "bd show returned an unexpected or duplicate issue id";
/// `bd children` row lacking a valid id.
pub(crate) const CHILDREN_ROW_NO_ID: &str = "bd children returned a row without a valid id";
/// `bd dep list` row with an invalid id.
pub(crate) const DEP_LIST_INVALID_ID: &str = "bd dep list returned an invalid id";
/// `bd dep list` row lacking its dependency type.
pub(crate) const DEP_LIST_NO_TYPE: &str = "bd dep list returned a row without dependency_type";
/// Graph plan output parent is missing or inaccessible.
pub(crate) const PLAN_PARENT_MISSING: &str = "output parent must exist and be accessible";
/// Graph plan destination is a symbolic link.
pub(crate) const PLAN_SYMLINK: &str = "graph plan destination must not be a symbolic link";
/// `bd create --graph` response without ids.
pub(crate) const CREATE_NO_IDS: &str = "bd create --graph response is missing ids";
/// `bd create --graph` ids that do not match the plan.
pub(crate) const CREATE_IDS_MISMATCH: &str =
    "bd create --graph response ids do not match the planned steps";
/// `bd create --graph` response missing a planned key.
pub(crate) const CREATE_NO_KEY: &str = "bd create --graph response is missing a planned key";
/// `bd create --graph` assigned a different id.
pub(crate) const CREATE_ID_DIFFERS: &str =
    "bd create --graph assigned an id different from the planned id";
/// Planned edge source did not resolve.
pub(crate) const EDGE_SOURCE_UNRESOLVED: &str = "planned edge source did not resolve";
/// Planned edge destination did not resolve.
pub(crate) const EDGE_DESTINATION_UNRESOLVED: &str = "planned edge destination did not resolve";
/// Local preflight found a blocking dependency cycle.
pub(crate) const PLAN_CYCLE: &str =
    "graph contains a blocking dependency cycle (local plan preflight)";
/// Relations cannot be used with registry pour.
pub(crate) const REGISTRY_POUR_RELATIONS: &str = "relations are unavailable for registry pour";
/// Output destination is neither a file nor absent.
pub(crate) const DESTINATION_NOT_FILE: &str =
    "destination must be a regular file or a nonexistent path";
/// Suffix of a partial-apply message whose last write is uncertain.
pub(crate) const PARTIAL_UNCERTAIN_SUFFIX: &str =
    "; write outcome uncertain, reconcile before retry";
/// Change-summary label.
pub(crate) const CHANGE_EDGE_TYPE: &str = "edge type changes";
/// Change-summary label.
pub(crate) const CHANGE_REMOVED_EDGES: &str = "removed internal edges";
/// Change-summary label.
pub(crate) const CHANGE_RETAINED_EDGES: &str = "retained external edges";
/// Change-summary label.
pub(crate) const CHANGE_REMOVED_NODES: &str = "removed nodes retained";
/// Change-summary label.
pub(crate) const CHANGE_NEW_NODES: &str = "new nodes";
/// Change-summary label.
pub(crate) const CHANGE_NEW_EDGES: &str = "new edges";
/// Change-summary label.
pub(crate) const CHANGE_FIELDS: &str = "field changes";
/// Deserializer expectation for Beads variables.
pub(crate) const EXPECT_VARIABLES: &str = "a JSON object of string Beads variables";
/// Deserializer expectation for a JSON object.
pub(crate) const EXPECT_OBJECT: &str = "a JSON object";
/// Partial-apply cause when a multi-write apply failed part-way.
pub(crate) const APPLY_PARTIAL_WRITES: &str = "{cause}; applied {applied} of {total} writes, {pending} pending; rerun the same command to finish";
/// Cause of a failed read-back after writes.
pub(crate) const READBACK_FAILED: &str = "read-back failed after writes: {cause}";
/// Rule when the output destination cannot be inspected.
pub(crate) const INSPECT_DESTINATION: &str = "cannot inspect output destination: {error}";
/// Rule when a rendered output cannot be published.
pub(crate) const PUBLISH_OUTPUT: &str = "cannot publish output: {message}";
/// Refusal of a duplicate top-level request key.
pub(crate) const DUPLICATE_FIELD: &str = "duplicate field `{key}`";
/// Relation rules: the `option` variable is not a string.
pub(crate) const OPTION_NOT_STRING: &str = "variable `option` must be a string";
/// Relation rules: the `option` variable is missing.
pub(crate) const OPTION_MISSING: &str = "missing variable `option`";
/// Relation rules: the selected option is not declared.
pub(crate) const UNKNOWN_OPTION: &str = "unknown option `{option}`";
/// Relation rules: a referenced variable is missing.
pub(crate) const VARIABLE_MISSING: &str = "missing variable `{name}`";
/// Relation rules: an `each` variable is not a list of strings.
pub(crate) const VARIABLE_NOT_LIST: &str = "variable `{name}` must be a list of strings";
/// Relation rules: a format placeholder is malformed.
pub(crate) const PLACEHOLDER_INVALID: &str = "invalid placeholder in `{source}`";
/// Relation rules: a scalar placeholder received a non-scalar variable.
pub(crate) const VARIABLE_NOT_SCALAR: &str =
    "variable `{name}` must be a string, number, or boolean";
/// The child process stdout pipe was not captured.
pub(crate) const CHILD_STDOUT_UNCAPTURED: &str = "child stdout was not captured";
/// The child process stderr pipe was not captured.
pub(crate) const CHILD_STDERR_UNCAPTURED: &str = "child stderr was not captured";
/// Refusal of an unknown `render_by` value.
pub(crate) const RENDER_BY_INVALID: &str = "render_by must be sc-compose or bd";

/// An integer token that cannot be represented exactly by the request format.
pub(crate) const INTEGER_OUT_OF_RANGE: &str = "integer {value} is outside the supported range";
