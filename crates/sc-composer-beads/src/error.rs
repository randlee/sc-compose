//! Stable Beads composition failures.

#[cfg(test)]
mod code_table_tests;
mod presentation;

pub use crate::revision::GraphConflictReason;
pub use presentation::shell_quote;
pub use sc_composer::escape_human_text;

use std::path::PathBuf;

use thiserror::Error;

use crate::contract::{BeadId, BeadStage, GraphDependencyType, MissingEdge};

wire_enum! {
    /// Closed wire vocabulary for graph identifier and scope fields (ADR-0023).
    pub enum GraphIdField {
        /// A bead identifier.
        Bead = "bead",
        /// An attachment reference.
        Ref = "ref",
        /// A formula step identifier.
        Step = "step",
        /// A content digest.
        Digest = "digest",
        /// A formula name.
        Formula = "formula",
        /// A dependency type token.
        DependencyType = "dependency_type",
        /// The top-level attachment parent.
        Parent = "parent",
    }
}

impl GraphIdField {
    /// Return the grammar rule an identifier of this field must satisfy.
    #[must_use]
    pub fn rule(self) -> &'static str {
        match self {
            Self::Bead => "bead ids are non-empty and contain no whitespace or control characters",
            Self::Ref => "ref is [A-Za-z0-9_-]{1,32}",
            Self::Step => "step is [A-Za-z0-9_]{1,64}; hyphens are forbidden",
            Self::Digest => "digest is sha256: plus exactly 64 lowercase hex digits",
            Self::Formula => {
                "formula contains ASCII letters, digits, underscores, dots and hyphens; no leading dot/hyphen or consecutive dots"
            }
            Self::DependencyType => {
                "dependency_type starts with an ASCII letter followed by ASCII letters, digits, underscores or hyphens"
            }
            Self::Parent => {
                "parent bead id must be non-empty and contain no whitespace or control characters"
            }
        }
    }
}
pub(crate) fn graph_apply_recovery(command: &[String]) -> &'static str {
    if command.is_empty() {
        "correct the graph plan and retry; no graph write was attempted"
    } else if command.iter().any(|arg| arg == "--dry-run") {
        "fix bd and retry; no graph write was attempted"
    } else {
        "fix bd and rerun the same command; earlier writes may have been applied"
    }
}

/// Stable errors returned before or during Beads composition.
///
/// Serializes as `code` and `message`, with additive `details` and `recovery`
/// fields for graph failures and request-file read failures. Errors without
/// structured context serialize those additive fields as null.
///
/// Adapters must not match every variant: the enum is `#[non_exhaustive]`,
/// so new conditions are additive. Use [`BeadComposeError::code`],
/// [`BeadComposeError::stage`] and [`BeadComposeError::class`] instead.
///
/// ```compile_fail,E0004
/// # use sc_composer_beads::BeadComposeError;
/// # fn exit(error: &BeadComposeError) -> u8 {
/// // A downstream match without a wildcard arm does not compile.
/// # match error {
/// #     BeadComposeError::RequestReadFailed { .. } => 0,
/// #     BeadComposeError::RequestDeserializationFailed { .. } => 0,
/// #     BeadComposeError::RelationEndpointInvalid { .. } => 0,
/// #     BeadComposeError::UnknownSchema { .. } => 0,
/// #     BeadComposeError::FormulaPathNotFile { .. } => 0,
/// #     BeadComposeError::FormulaExtensionUnsupported { .. } => 0,
/// #     BeadComposeError::TemplatePathInvalid { .. } => 0,
/// #     BeadComposeError::OutputPathInvalid { .. } => 0,
/// #     BeadComposeError::TemplateOutsideWorkingDirectory { .. } => 0,
/// #     BeadComposeError::OutputOutsideWorkingDirectory { .. } => 0,
/// #     BeadComposeError::OutputPathSymlink { .. } => 0,
/// #     BeadComposeError::PathNotUtf8 { .. } => 0,
/// #     BeadComposeError::BeadVariableKeyInvalid { .. } => 0,
/// #     BeadComposeError::BeadVariableKeyDuplicate { .. } => 0,
/// #     BeadComposeError::BeadVariableValueInvalid { .. } => 0,
/// #     BeadComposeError::FormulaNameRequired => 0,
/// #     BeadComposeError::PourAuthorizationRequired => 0,
/// #     BeadComposeError::PourAuthorizationInvalid => 0,
/// #     BeadComposeError::BdUnavailable { .. } => 0,
/// #     BeadComposeError::ProcessArgumentInvalid { .. } => 0,
/// #     BeadComposeError::ProcessOutputLimitExceeded { .. } => 0,
/// #     BeadComposeError::RenderFailed { .. } => 0,
/// #     BeadComposeError::CookFailed { .. } => 0,
/// #     BeadComposeError::ActiveRegistryResolutionFailed { .. } => 0,
/// #     BeadComposeError::FormulaOutsideActiveRegistry { .. } => 0,
/// #     BeadComposeError::FormulaRegistryAmbiguous { .. } => 0,
/// #     BeadComposeError::PreviewPourFailed { .. } => 0,
/// #     BeadComposeError::PourFailed { .. } => 0,
/// #     BeadComposeError::GraphParentNotFound { .. } => 0,
/// #     BeadComposeError::GraphIdInvalid { .. } => 0,
/// #     BeadComposeError::GraphScopeMismatch { .. } => 0,
/// #     BeadComposeError::GraphFormulaUnsupported { .. } => 0,
/// #     BeadComposeError::GraphRelationInvalid { .. } => 0,
/// #     BeadComposeError::GraphConflict { .. } => 0,
/// #     BeadComposeError::GraphEdgeConflict { .. } => 0,
/// #     BeadComposeError::GraphEdgeMissing { .. } => 0,
/// #     BeadComposeError::GraphReadFailed { .. } => 0,
/// #     BeadComposeError::GraphApplyFailed { .. } => 0,
/// #     BeadComposeError::GraphApplyUnconfirmed { .. } => 0,
/// # }
/// # }
/// ```
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum BeadComposeError {
    /// The primary operation failed and its private staging directory could not be removed.
    #[error("{error}")]
    CleanupFailed {
        /// Original operation failure, retaining its protocol classification.
        #[source]
        error: Box<BeadComposeError>,
        /// Private staging path that could not be removed.
        path: PathBuf,
        /// Filesystem cleanup failure.
        cleanup: std::io::Error,
    },
    /// The request file could not be read as UTF-8.
    #[error(
        "could not read Beads request `{path}`: {source}; check that the request path exists and is a readable UTF-8 file"
    )]
    RequestReadFailed {
        /// Request path supplied by the caller.
        path: PathBuf,
        /// Native I/O error, retaining its kind and operating-system context.
        source: std::io::Error,
    },
    /// The JSON request did not deserialize into the versioned contract.
    #[error("invalid Beads composition request: {message}")]
    RequestDeserializationFailed {
        /// Serializer diagnostic retained for callers and logs.
        message: String,
    },
    /// The direct-pour arguments do not describe a valid operation.
    #[error("invalid direct-pour request: {message}")]
    DirectRequestInvalid {
        /// Explanation of the invalid arguments.
        message: String,
    },
    /// Direct-pour private staging could not be created or resolved.
    #[error(
        "cannot prepare private formula staging at `{path}`: {source}; check directory permissions"
    )]
    DirectStagingFailed {
        /// Path being prepared.
        path: PathBuf,
        /// Underlying failure.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A direct-pour source could not be located or resolved.
    #[error(
        "cannot locate formula source `{path}`: {source}; check the source path and permissions"
    )]
    DirectSourceFailed {
        /// Requested formula path.
        path: PathBuf,
        /// Underlying failure.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A direct-pour source snapshot could not be captured or written.
    #[error(
        "cannot snapshot formula source `{path}`: {source}; check source includes and destination permissions"
    )]
    DirectSnapshotFailed {
        /// Source or destination path involved in the failure.
        path: PathBuf,
        /// Underlying failure.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A relation endpoint omitted its recognized step or bead prefix.
    #[error("endpoint `{value}` must have a step: or bead: prefix (ADR-0023)")]
    RelationEndpointInvalid {
        /// Endpoint string with an unrecognized or missing prefix.
        value: String,
    },
    /// A formula relation-rule sidecar could not be read or expanded.
    #[error("invalid relation rules in `{path}` ({reason}): {detail}")]
    RelationRuleInvalid {
        /// Sidecar path.
        path: PathBuf,
        /// Stable machine-readable failure reason.
        reason: RelationRuleInvalidReason,
        /// Human-readable context for the refusal.
        detail: String,
    },
    /// The request selected an unsupported protocol schema.
    #[error("unsupported Beads composition schema `{actual}`")]
    UnknownSchema {
        /// Unsupported schema value supplied by the caller.
        actual: String,
    },
    /// A formula path was not a regular file.
    #[error("formula path is not a file: {path}")]
    FormulaPathNotFile {
        /// Path that did not resolve to a regular file.
        path: PathBuf,
    },
    /// A formula path has an unsupported extension.
    #[error("unsupported formula extension: {path}")]
    FormulaExtensionUnsupported {
        /// Path whose formula extension is unsupported.
        path: PathBuf,
    },
    /// A template path could not be normalized safely.
    #[error("invalid template path: {path}")]
    TemplatePathInvalid {
        /// Template path that could not be normalized safely.
        path: PathBuf,
        /// Underlying filesystem failure, when normalization reached the filesystem.
        #[source]
        source: Option<Box<std::io::Error>>,
    },
    /// The rendered-formula output path could not be normalized.
    #[error("invalid rendered_formula output path `{path}`: {rule}")]
    OutputPathInvalid {
        /// Output path supplied by the request.
        path: PathBuf,
        /// Rule that the output path failed.
        rule: String,
    },
    /// The graph-plan output path cannot be written safely.
    #[error("invalid graph plan output path `{path}`: {rule}")]
    GraphPlanPathInvalid {
        /// Graph plan path derived beside the rendered formula.
        path: PathBuf,
        /// Rule that the graph plan path failed.
        rule: String,
    },
    /// A template path escaped the working directory.
    #[error("template path escapes working directory: {path}")]
    TemplateOutsideWorkingDirectory {
        /// Canonical template path outside the configured working directory.
        path: PathBuf,
    },
    /// A rendered output path escaped the working directory.
    #[error("output path escapes working directory: {path}")]
    OutputOutsideWorkingDirectory {
        /// Canonical ordinary output path outside the configured working directory.
        path: PathBuf,
    },
    /// The final output path is a symbolic link and cannot be written safely.
    #[error("rendered output path is a symbolic link: {path}")]
    OutputPathSymlink {
        /// Final output path that resolved to a symbolic link.
        path: PathBuf,
    },
    /// A direct-Rust request supplied a path that cannot be represented in a
    /// direct UTF-8 `bd` argument.
    #[error("Beads composition paths must be valid UTF-8: {path}")]
    PathNotUtf8 {
        /// Non-UTF-8 request path rejected before rendering or process launch.
        path: PathBuf,
    },
    /// A Beads variable key is malformed.
    #[error("invalid Beads variable key `{key}`")]
    BeadVariableKeyInvalid {
        /// Malformed runtime-variable key.
        key: String,
    },
    /// A Beads variable key was supplied more than once.
    #[error("duplicate Beads variable key `{key}`")]
    BeadVariableKeyDuplicate {
        /// Duplicate runtime-variable key.
        key: String,
    },
    /// A Beads variable value contains a byte that cannot be passed in argv.
    #[error("invalid Beads variable value for `{key}`: {value:?}")]
    BeadVariableValueInvalid {
        /// Runtime-variable key whose value was rejected.
        key: String,
        /// Rejected runtime-variable value, rendered with escapes for control bytes.
        value: String,
    },
    /// Preview or persistent pour omitted the formula name.
    #[error("formula name is required for pour operations")]
    FormulaNameRequired,
    /// Persistent pour omitted the required authorization sentinel.
    #[error("persistent Beads creation requires explicit authorization")]
    PourAuthorizationRequired,
    /// Persistent pour supplied an unsupported authorization value.
    #[error("persistent Beads creation authorization is invalid")]
    PourAuthorizationInvalid,
    /// The configured `bd` executable could not be started.
    #[error("Beads executable is unavailable: {executable}")]
    BdUnavailable {
        /// Configured executable that could not be started.
        executable: PathBuf,
    },
    /// The process started but output capture or waiting failed.
    #[error("failed to capture Beads process `{executable}`: {source}")]
    ProcessCaptureFailed {
        /// Executable that started.
        executable: PathBuf,
        /// Underlying capture or wait failure.
        #[source]
        source: Box<std::io::Error>,
    },
    /// A process argument could not be represented by the operating system.
    #[error("invalid argument for Beads executable `{executable}`: {message}")]
    ProcessArgumentInvalid {
        /// Configured executable receiving the invalid argument.
        executable: PathBuf,
        /// Operating-system diagnostic describing the invalid argument.
        message: String,
    },
    /// A `bd` stage exceeded the per-stream output capture policy.
    #[error("Beads {stage:?} output exceeded the {limit_bytes}-byte capture limit")]
    ProcessOutputLimitExceeded {
        /// Stage whose child process exceeded the capture bound.
        stage: BeadStage,
        /// Per-stream hard output capture limit in bytes.
        limit_bytes: usize,
    },
    /// Formula rendering failed before Beads validation.
    #[error("formula rendering failed: {message}")]
    RenderFailed {
        /// Rendering failure details retained for diagnostics.
        message: String,
    },
    /// `bd cook --dry-run` failed.
    #[error("Beads formula validation failed: {cause}")]
    CookFailed {
        /// Exit status returned by `bd cook`, if it started.
        exit_status: Option<i32>,
        /// Short diagnostic returned by `bd cook` or its output parser.
        cause: String,
    },
    /// `bd where --json` failed or returned unusable output.
    #[error("active Beads registry resolution failed")]
    ActiveRegistryResolutionFailed {
        /// Exit status returned by `bd where`, if it started.
        exit_status: Option<i32>,
        /// Original discovery failure, when one is available.
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },
    /// The rendered formula did not belong to the active registry.
    #[error("formula is outside the active Beads registry: {path}")]
    FormulaOutsideActiveRegistry {
        /// Rendered formula path outside the active Beads registry.
        path: PathBuf,
    },
    /// Both TOML and JSON formulas exist for the requested name.
    #[error("active Beads registry has ambiguous formula `{formula_name}`")]
    FormulaRegistryAmbiguous {
        /// Formula name with both TOML and JSON entries in the active registry.
        formula_name: String,
    },
    /// `bd mol pour --dry-run` failed.
    #[error("Beads pour preview failed")]
    PreviewPourFailed {
        /// Exit status returned by preview `bd mol pour`, if it started.
        exit_status: Option<i32>,
    },
    /// Authorized persistent `bd mol pour` failed.
    #[error("persistent Beads pour failed")]
    PourFailed {
        /// Exit status returned by persistent `bd mol pour`, if it started.
        exit_status: Option<i32>,
    },
    /// `ParentNotFound` condition from ADR-0023.
    #[error("graph parent `{parent}` does not exist; create it or name an existing bead")]
    GraphParentNotFound {
        /// Missing parent.
        parent: BeadId,
    },
    /// `IdInvalid` condition from ADR-0023.
    #[error(
        "invalid graph {field} `{value}`; follow ADR-0023: {rule}",
        rule = .field.rule()
    )]
    GraphIdInvalid {
        /// Invalid identifier field.
        field: GraphIdField,
        /// Rejected value.
        value: String,
    },
    /// `ScopeMismatch` condition from ADR-0023.
    #[error(
        "graph scope {field} disagrees with `{value}`; make compose_variables agree with the top-level parent/ref"
    )]
    GraphScopeMismatch {
        /// Mismatched scope field.
        field: GraphIdField,
        /// Conflicting value.
        value: String,
    },
    /// `FormulaUnsupported` condition from ADR-0023.
    #[error(
        "unsupported graph formula: {reason}; express the construct in the template or use registry pour"
    )]
    GraphFormulaUnsupported {
        /// Unsupported construct.
        reason: GraphFormulaUnsupportedReason,
    },
    /// `RelationInvalid` condition from ADR-0023.
    #[error("invalid graph relation {index}: {reason}; correct the relation")]
    GraphRelationInvalid {
        /// Zero-based relation index.
        index: usize,
        /// Relation rejection reason.
        reason: GraphRelationInvalidReason,
    },
    /// The existing graph differs from the requested pour.
    #[error("graph plan changed ({reason}): {}; run sc-compose bead repour to apply these changes", crate::revision::change_summary(.changes))]
    GraphPlanChanged {
        /// Conflict reason.
        reason: GraphConflictReason,
        /// Observed differences.
        changes: Vec<crate::revision::GraphChange>,
    },
    /// The database contains uncommitted changes.
    #[error("database has uncommitted changes; run bd dolt commit or use --allow-uncommitted")]
    GraphDirty,
    /// The database cleanliness could not be determined.
    #[error(
        "database cleanliness is unknown: {cause}; run bd dolt commit or use --allow-uncommitted"
    )]
    GraphDirtyUnknown {
        /// Stable code of the failed probe or response parsing error.
        cause_code: String,
        /// Why the bd probe failed.
        cause: String,
    },
    /// Revision stopped after one or more operations.
    #[error("graph apply partially completed: {details}; reconcile and rerun repour")]
    GraphApplyPartial {
        /// Confirmed and remaining work.
        details: Box<crate::revision::GraphApplyPartial>,
    },
    /// `Conflict` condition from ADR-0023.
    #[error("graph bead `{id}` conflicts: {reason}; inspect its ownership or use a new ref")]
    GraphConflict {
        /// Conflicting planned bead.
        id: BeadId,
        /// Ownership conflict reason.
        reason: GraphConflictReason,
    },
    /// `EdgeConflict` condition from ADR-0023.
    #[error(
        "graph edge {from} -> {to} has type `{existing}`, requested `{requested}`; inspect the edge or change the relation"
    )]
    GraphEdgeConflict {
        /// Dependent bead.
        from: BeadId,
        /// Dependency bead.
        to: BeadId,
        /// Existing edge type.
        existing: GraphDependencyType,
        /// Requested edge type.
        requested: GraphDependencyType,
    },
    /// `EdgeMissing` condition from ADR-0023.
    #[error("graph edges missing; repair then retry: {}", joined_missing_edge_commands(.edges))]
    GraphEdgeMissing {
        /// Non-empty missing edges in plan order; repair each before retrying.
        edges: Vec<MissingEdge>,
    },
    /// `ReadFailed` condition from ADR-0023.
    #[error(
        "graph read failed ({status:?}): {cause}; {command:?}; fix bd and retry, nothing was written"
    )]
    GraphReadFailed {
        /// Attempted bd argv.
        command: Vec<String>,
        /// Exit status, or None when killed by a signal.
        status: Option<i32>,
        /// Short diagnostic for the process, parse, or response-shape failure.
        cause: String,
    },
    /// `ApplyFailed` condition from ADR-0023.
    #[error(
        "graph apply failed ({status:?}): {cause}; {command:?}; {}", graph_apply_recovery(.command)
    )]
    GraphApplyFailed {
        /// Attempted bd argv, or empty for local plan preflight.
        command: Vec<String>,
        /// Exit status, or None for local preflight or a signal.
        status: Option<i32>,
        /// Short diagnostic for the process, parse, or response-shape failure.
        cause: String,
    },
    /// `ApplyUnconfirmed` condition from ADR-0023: `bd create --graph` exited
    /// 0, so its transaction may have committed, but its response could not
    /// be consumed.
    #[error(
        "graph apply unconfirmed: {cause}; {command:?}; bd exited 0, so beads may have been created; {}",
        unconfirmed_apply_reconcile(.ids)
    )]
    GraphApplyUnconfirmed {
        /// Attempted bd argv.
        command: Vec<String>,
        /// Short diagnostic for the response-shape or id-mapping failure.
        cause: String,
        /// Known bead ids to inspect: the attach parent and planned step ids.
        /// Empty for a by-path pour, whose root id only bd assigns.
        ids: Vec<BeadId>,
    },
}

pub(crate) fn short_cause(message: &str) -> String {
    let first_line = message
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(message);
    let cause = first_line.trim().chars().take(256).collect::<String>();
    if cause.is_empty() {
        "no diagnostic provided".to_owned()
    } else {
        cause
    }
}

impl BeadComposeError {
    /// Stable invalid direct-pour request code.
    pub const DIRECT_REQUEST_INVALID_CODE: &'static str = "BEADS_DIRECT_REQUEST_INVALID";
    /// Stable direct-pour staging failure code.
    pub const DIRECT_STAGING_FAILED_CODE: &'static str = "BEADS_DIRECT_STAGING_FAILED";
    /// Stable direct-pour source lookup failure code.
    pub const DIRECT_SOURCE_FAILED_CODE: &'static str = "BEADS_DIRECT_SOURCE_FAILED";
    /// Stable direct-pour source snapshot failure code.
    pub const DIRECT_SNAPSHOT_FAILED_CODE: &'static str = "BEADS_DIRECT_SNAPSHOT_FAILED";
    /// Stable code for [`BeadComposeError::ProcessCaptureFailed`].
    const BD_CAPTURE_FAILED_CODE: &'static str = "BEADS_BD_CAPTURE_FAILED";

    /// Stable code for request-file read failures.
    pub const REQUEST_READ_FAILED_CODE: &'static str = "BEADS_REQUEST_READ_FAILED";

    /// Stable code for malformed requests, available without constructing an error.
    pub const REQUEST_DESERIALIZATION_FAILED_CODE: &'static str =
        "BEADS_REQUEST_DESERIALIZATION_FAILED";

    /// Stable code for [`BeadComposeError::RelationEndpointInvalid`].
    pub const RELATION_ENDPOINT_INVALID_CODE: &'static str = "BEADS_RELATION_ENDPOINT_INVALID";

    /// Stable code for [`BeadComposeError::RelationRuleInvalid`].
    pub const RELATION_RULE_INVALID_CODE: &'static str = "BEADS_RELATION_RULE_INVALID";

    /// Stable code for [`BeadComposeError::UnknownSchema`].
    pub const UNKNOWN_SCHEMA_CODE: &'static str = "BEADS_UNKNOWN_SCHEMA";

    /// Stable code for [`BeadComposeError::FormulaPathNotFile`].
    pub const FORMULA_NOT_FILE_CODE: &'static str = "BEADS_FORMULA_NOT_FILE";

    /// Stable code for [`BeadComposeError::FormulaExtensionUnsupported`].
    pub const FORMULA_EXTENSION_UNSUPPORTED_CODE: &'static str =
        "BEADS_FORMULA_EXTENSION_UNSUPPORTED";

    /// Stable code for [`BeadComposeError::TemplatePathInvalid`].
    pub const TEMPLATE_PATH_INVALID_CODE: &'static str = "BEADS_TEMPLATE_PATH_INVALID";

    /// Stable code for [`BeadComposeError::OutputPathInvalid`].
    pub const OUTPUT_PATH_INVALID_CODE: &'static str = "BEADS_OUTPUT_PATH_INVALID";

    /// Stable code for [`BeadComposeError::TemplateOutsideWorkingDirectory`].
    pub const TEMPLATE_OUTSIDE_WORKING_DIR_CODE: &'static str =
        "BEADS_TEMPLATE_OUTSIDE_WORKING_DIR";

    /// Stable code for [`BeadComposeError::OutputOutsideWorkingDirectory`].
    pub const OUTPUT_OUTSIDE_WORKING_DIR_CODE: &'static str = "BEADS_OUTPUT_OUTSIDE_WORKING_DIR";

    /// Stable code for [`BeadComposeError::OutputPathSymlink`].
    pub const OUTPUT_PATH_SYMLINK_CODE: &'static str = "BEADS_OUTPUT_PATH_SYMLINK";

    /// Stable code for [`BeadComposeError::PathNotUtf8`].
    pub const PATH_NOT_UTF8_CODE: &'static str = "BEADS_PATH_NOT_UTF8";

    /// Stable code for [`BeadComposeError::BeadVariableKeyInvalid`].
    pub const VARIABLE_KEY_INVALID_CODE: &'static str = "BEADS_VARIABLE_KEY_INVALID";

    /// Stable code for [`BeadComposeError::BeadVariableKeyDuplicate`].
    pub const VARIABLE_KEY_DUPLICATE_CODE: &'static str = "BEADS_VARIABLE_KEY_DUPLICATE";

    /// Stable code for [`BeadComposeError::BeadVariableValueInvalid`].
    pub const VARIABLE_VALUE_INVALID_CODE: &'static str = "BEADS_VARIABLE_VALUE_INVALID";

    /// Stable code for [`BeadComposeError::FormulaNameRequired`].
    pub const FORMULA_NAME_REQUIRED_CODE: &'static str = "BEADS_FORMULA_NAME_REQUIRED";

    /// Stable code for [`BeadComposeError::PourAuthorizationRequired`].
    pub const POUR_AUTH_REQUIRED_CODE: &'static str = "BEADS_POUR_AUTH_REQUIRED";

    /// Stable code for [`BeadComposeError::PourAuthorizationInvalid`].
    pub const POUR_AUTH_INVALID_CODE: &'static str = "BEADS_POUR_AUTH_INVALID";

    /// Stable code for [`BeadComposeError::BdUnavailable`].
    pub const BD_UNAVAILABLE_CODE: &'static str = "BEADS_BD_UNAVAILABLE";

    /// Stable code for [`BeadComposeError::ProcessArgumentInvalid`].
    pub const PROCESS_ARGUMENT_INVALID_CODE: &'static str = "BEADS_PROCESS_ARGUMENT_INVALID";

    /// Stable code for [`BeadComposeError::ProcessOutputLimitExceeded`].
    pub const PROCESS_OUTPUT_LIMIT_CODE: &'static str = "BEADS_PROCESS_OUTPUT_LIMIT";

    /// Stable code for [`BeadComposeError::RenderFailed`].
    pub const RENDER_FAILED_CODE: &'static str = "BEADS_RENDER_FAILED";

    /// Stable code for [`BeadComposeError::CookFailed`].
    pub const COOK_FAILED_CODE: &'static str = "BEADS_COOK_FAILED";

    /// Stable code for [`BeadComposeError::ActiveRegistryResolutionFailed`].
    pub const WHERE_FAILED_CODE: &'static str = "BEADS_WHERE_FAILED";

    /// Stable code for [`BeadComposeError::FormulaOutsideActiveRegistry`].
    pub const FORMULA_OUTSIDE_ACTIVE_REGISTRY_CODE: &'static str =
        "BEADS_FORMULA_OUTSIDE_ACTIVE_REGISTRY";

    /// Stable code for [`BeadComposeError::FormulaRegistryAmbiguous`].
    pub const FORMULA_REGISTRY_AMBIGUOUS_CODE: &'static str = "BEADS_FORMULA_REGISTRY_AMBIGUOUS";

    /// Stable code for [`BeadComposeError::PreviewPourFailed`].
    pub const PREVIEW_POUR_FAILED_CODE: &'static str = "BEADS_PREVIEW_POUR_FAILED";

    /// Stable code for [`BeadComposeError::PourFailed`].
    pub const POUR_FAILED_CODE: &'static str = "BEADS_POUR_FAILED";

    /// Stable code for [`BeadComposeError::GraphParentNotFound`].
    pub const GRAPH_PARENT_NOT_FOUND_CODE: &'static str = "BEADS_GRAPH_PARENT_NOT_FOUND";

    /// Stable code for [`BeadComposeError::GraphIdInvalid`].
    pub const GRAPH_ID_INVALID_CODE: &'static str = "BEADS_GRAPH_ID_INVALID";

    /// Stable code for [`BeadComposeError::GraphScopeMismatch`].
    pub const GRAPH_SCOPE_MISMATCH_CODE: &'static str = "BEADS_GRAPH_SCOPE_MISMATCH";

    /// Stable code for [`BeadComposeError::GraphFormulaUnsupported`].
    pub const GRAPH_FORMULA_UNSUPPORTED_CODE: &'static str = "BEADS_GRAPH_FORMULA_UNSUPPORTED";

    /// Stable code for [`BeadComposeError::GraphRelationInvalid`].
    pub const GRAPH_RELATION_INVALID_CODE: &'static str = "BEADS_GRAPH_RELATION_INVALID";

    /// Stable code for [`BeadComposeError::GraphConflict`].
    pub const GRAPH_CONFLICT_CODE: &'static str = "BEADS_GRAPH_CONFLICT";

    /// Stable code for [`BeadComposeError::GraphEdgeConflict`].
    pub const GRAPH_EDGE_CONFLICT_CODE: &'static str = "BEADS_GRAPH_EDGE_CONFLICT";

    /// Stable code for [`BeadComposeError::GraphEdgeMissing`].
    pub const GRAPH_EDGE_MISSING_CODE: &'static str = "BEADS_GRAPH_EDGE_MISSING";

    /// Stable code for [`BeadComposeError::GraphReadFailed`].
    pub const GRAPH_READ_FAILED_CODE: &'static str = "BEADS_GRAPH_READ_FAILED";

    /// Stable code for [`BeadComposeError::GraphApplyFailed`].
    pub const GRAPH_APPLY_FAILED_CODE: &'static str = "BEADS_GRAPH_APPLY_FAILED";

    /// Stable code for [`BeadComposeError::GraphApplyUnconfirmed`].
    pub const GRAPH_APPLY_UNCONFIRMED_CODE: &'static str = "BEADS_GRAPH_APPLY_UNCONFIRMED";

    /// Stable code an adapter reports when it cannot deserialize a receipt
    /// returned by this library.
    pub const RECEIPT_DESERIALIZATION_FAILED_CODE: &'static str =
        "BEADS_RECEIPT_DESERIALIZATION_FAILED";

    /// Stable code an adapter reports when it cannot serialize a value it is
    /// returning to its caller (a receipt, graph or request field).
    pub const OUTPUT_SERIALIZATION_FAILED_CODE: &'static str = "BEADS_OUTPUT_SERIALIZATION_FAILED";

    /// Stable code for [`BeadComposeError::GraphDirty`].
    pub const GRAPH_DIRTY_CODE: &'static str = "BEADS_GRAPH_DIRTY";

    /// Stable code for [`BeadComposeError::GraphDirtyUnknown`].
    pub const GRAPH_DIRTY_UNKNOWN_CODE: &'static str = "BEADS_GRAPH_DIRTY_UNKNOWN";

    /// Stable code for [`BeadComposeError::GraphApplyPartial`].
    pub const GRAPH_APPLY_PARTIAL_CODE: &'static str = "BEADS_GRAPH_APPLY_PARTIAL";

    /// Every `BEADS_GRAPH_*` code, in ADR-0023 table order.
    pub const GRAPH_CODES: &'static [&'static str] = &[
        Self::GRAPH_PARENT_NOT_FOUND_CODE,
        Self::GRAPH_ID_INVALID_CODE,
        Self::GRAPH_SCOPE_MISMATCH_CODE,
        Self::GRAPH_FORMULA_UNSUPPORTED_CODE,
        Self::GRAPH_RELATION_INVALID_CODE,
        Self::GRAPH_CONFLICT_CODE,
        Self::GRAPH_EDGE_CONFLICT_CODE,
        Self::GRAPH_EDGE_MISSING_CODE,
        Self::GRAPH_READ_FAILED_CODE,
        Self::GRAPH_APPLY_FAILED_CODE,
        Self::GRAPH_APPLY_UNCONFIRMED_CODE,
        Self::GRAPH_DIRTY_CODE,
        Self::GRAPH_DIRTY_UNKNOWN_CODE,
        Self::GRAPH_APPLY_PARTIAL_CODE,
    ];

    /// Return the stage this error belongs to, or `None` for a request error
    /// found before any stage ran.
    #[must_use]
    pub const fn stage(&self) -> Option<BeadStage> {
        match self {
            Self::CleanupFailed { error, .. } => error.stage(),
            Self::ProcessOutputLimitExceeded { stage, .. } => Some(*stage),
            _ => self.spec().stage,
        }
    }

    /// Return whether this error rejects the request itself or reports a
    /// failure while executing it. The CLI maps these to exit 3 and 2.
    #[must_use]
    pub const fn class(&self) -> BeadErrorClass {
        self.spec().class
    }

    /// Describe a staging cleanup failure without discarding the primary error.
    #[must_use]
    pub fn cleanup_warning(&self) -> Option<crate::BeadDiagnostic> {
        match self {
            Self::CleanupFailed { path, cleanup, .. } => {
                Some(crate::direct::cleanup_warning(path, cleanup))
            }
            _ => None,
        }
    }

    /// Return the stable protocol code for this condition.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        self.spec().code
    }

    /// Return this condition's row of the [`BeadCode`] table.
    const fn spec(&self) -> BeadCode {
        match self {
            Self::CleanupFailed { error, .. } => error.spec(),
            Self::RequestReadFailed { .. } => BeadCode::REQUEST_READ_FAILED,
            Self::DirectRequestInvalid { .. } => BeadCode::DIRECT_REQUEST_INVALID,
            Self::DirectStagingFailed { .. } => BeadCode::DIRECT_STAGING_FAILED,
            Self::DirectSourceFailed { .. } => BeadCode::DIRECT_SOURCE_FAILED,
            Self::DirectSnapshotFailed { .. } => BeadCode::DIRECT_SNAPSHOT_FAILED,
            Self::RequestDeserializationFailed { .. } => BeadCode::REQUEST_DESERIALIZATION_FAILED,
            Self::RelationEndpointInvalid { .. } => BeadCode::RELATION_ENDPOINT_INVALID,
            Self::RelationRuleInvalid { .. } => BeadCode::RELATION_RULE_INVALID,
            Self::UnknownSchema { .. } => BeadCode::UNKNOWN_SCHEMA,
            Self::FormulaPathNotFile { .. } => BeadCode::FORMULA_NOT_FILE,
            Self::FormulaExtensionUnsupported { .. } => BeadCode::FORMULA_EXTENSION_UNSUPPORTED,
            Self::TemplatePathInvalid { .. } => BeadCode::TEMPLATE_PATH_INVALID,
            Self::OutputPathInvalid { .. } => BeadCode::OUTPUT_PATH_INVALID,
            Self::GraphPlanPathInvalid { .. } => BeadCode::GRAPH_PLAN_PATH_INVALID,
            Self::TemplateOutsideWorkingDirectory { .. } => BeadCode::TEMPLATE_OUTSIDE_WORKING_DIR,
            Self::OutputOutsideWorkingDirectory { .. } => BeadCode::OUTPUT_OUTSIDE_WORKING_DIR,
            Self::OutputPathSymlink { .. } => BeadCode::OUTPUT_PATH_SYMLINK,
            Self::PathNotUtf8 { .. } => BeadCode::PATH_NOT_UTF8,
            Self::BeadVariableKeyInvalid { .. } => BeadCode::VARIABLE_KEY_INVALID,
            Self::BeadVariableKeyDuplicate { .. } => BeadCode::VARIABLE_KEY_DUPLICATE,
            Self::BeadVariableValueInvalid { .. } => BeadCode::VARIABLE_VALUE_INVALID,
            Self::FormulaNameRequired => BeadCode::FORMULA_NAME_REQUIRED,
            Self::PourAuthorizationRequired => BeadCode::POUR_AUTH_REQUIRED,
            Self::PourAuthorizationInvalid => BeadCode::POUR_AUTH_INVALID,
            Self::BdUnavailable { .. } => BeadCode::BD_UNAVAILABLE,
            Self::ProcessCaptureFailed { .. } => BeadCode::BD_CAPTURE_FAILED,
            Self::ProcessArgumentInvalid { .. } => BeadCode::PROCESS_ARGUMENT_INVALID,
            Self::ProcessOutputLimitExceeded { .. } => BeadCode::PROCESS_OUTPUT_LIMIT,
            Self::RenderFailed { .. } => BeadCode::RENDER_FAILED,
            Self::CookFailed { .. } => BeadCode::COOK_FAILED,
            Self::ActiveRegistryResolutionFailed { .. } => BeadCode::WHERE_FAILED,
            Self::FormulaOutsideActiveRegistry { .. } => BeadCode::FORMULA_OUTSIDE_ACTIVE_REGISTRY,
            Self::FormulaRegistryAmbiguous { .. } => BeadCode::FORMULA_REGISTRY_AMBIGUOUS,
            Self::PreviewPourFailed { .. } => BeadCode::PREVIEW_POUR_FAILED,
            Self::PourFailed { .. } => BeadCode::POUR_FAILED,
            Self::GraphParentNotFound { .. } => BeadCode::GRAPH_PARENT_NOT_FOUND,
            Self::GraphIdInvalid { .. } => BeadCode::GRAPH_ID_INVALID,
            Self::GraphScopeMismatch { .. } => BeadCode::GRAPH_SCOPE_MISMATCH,
            Self::GraphFormulaUnsupported { .. } => BeadCode::GRAPH_FORMULA_UNSUPPORTED,
            Self::GraphRelationInvalid { .. } => BeadCode::GRAPH_RELATION_INVALID,
            Self::GraphConflict { .. } => BeadCode::GRAPH_CONFLICT,
            Self::GraphPlanChanged { .. } => BeadCode::GRAPH_PLAN_CHANGED,
            Self::GraphEdgeConflict { .. } => BeadCode::GRAPH_EDGE_CONFLICT,
            Self::GraphEdgeMissing { .. } => BeadCode::GRAPH_EDGE_MISSING,
            Self::GraphReadFailed { .. } => BeadCode::GRAPH_READ_FAILED,
            Self::GraphDirty => BeadCode::GRAPH_DIRTY,
            Self::GraphDirtyUnknown { .. } => BeadCode::GRAPH_DIRTY_UNKNOWN,
            Self::GraphApplyPartial { .. } => BeadCode::GRAPH_APPLY_PARTIAL,
            Self::GraphApplyFailed { .. } => BeadCode::GRAPH_APPLY_FAILED,
            Self::GraphApplyUnconfirmed { .. } => BeadCode::GRAPH_APPLY_UNCONFIRMED,
        }
    }
}

/// One row of the `BEADS_*` table: the code, class and stage of one
/// [`BeadComposeError`] condition. Two conditions share a code with
/// different rows (`GRAPH_PLAN_PATH_INVALID`, `GRAPH_PLAN_CHANGED`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BeadCode {
    code: &'static str,
    class: BeadErrorClass,
    /// `None` before any stage ran; a process output limit uses its own stage.
    stage: Option<BeadStage>,
}

macro_rules! bead_codes {
    (@stage) => { None };
    (@stage $stage:ident) => { Some(BeadStage::$stage) };
    ($($name:ident = $code:ident, $class:ident $(, $stage:ident)?;)*) => {
        impl BeadCode {
            $(
                const $name: Self = Self {
                    code: BeadComposeError::$code,
                    class: BeadErrorClass::$class,
                    stage: bead_codes!(@stage $($stage)?),
                };
            )*
            /// Every row, in registry order.
            #[cfg(test)]
            const ALL: &'static [Self] = &[$(Self::$name),*];
        }
    };
}

bead_codes! {
    REQUEST_READ_FAILED = REQUEST_READ_FAILED_CODE, Request;
    DIRECT_REQUEST_INVALID = DIRECT_REQUEST_INVALID_CODE, Request;
    DIRECT_STAGING_FAILED = DIRECT_STAGING_FAILED_CODE, Execution;
    DIRECT_SOURCE_FAILED = DIRECT_SOURCE_FAILED_CODE, Execution;
    DIRECT_SNAPSHOT_FAILED = DIRECT_SNAPSHOT_FAILED_CODE, Execution;
    REQUEST_DESERIALIZATION_FAILED = REQUEST_DESERIALIZATION_FAILED_CODE, Request;
    RELATION_ENDPOINT_INVALID = RELATION_ENDPOINT_INVALID_CODE, Request;
    RELATION_RULE_INVALID = RELATION_RULE_INVALID_CODE, Request;
    UNKNOWN_SCHEMA = UNKNOWN_SCHEMA_CODE, Request;
    FORMULA_NOT_FILE = FORMULA_NOT_FILE_CODE, Request;
    FORMULA_EXTENSION_UNSUPPORTED = FORMULA_EXTENSION_UNSUPPORTED_CODE, Request;
    TEMPLATE_PATH_INVALID = TEMPLATE_PATH_INVALID_CODE, Request;
    OUTPUT_PATH_INVALID = OUTPUT_PATH_INVALID_CODE, Request;
    GRAPH_PLAN_PATH_INVALID = OUTPUT_PATH_INVALID_CODE, Execution, Repour;
    TEMPLATE_OUTSIDE_WORKING_DIR = TEMPLATE_OUTSIDE_WORKING_DIR_CODE, Request;
    OUTPUT_OUTSIDE_WORKING_DIR = OUTPUT_OUTSIDE_WORKING_DIR_CODE, Request;
    OUTPUT_PATH_SYMLINK = OUTPUT_PATH_SYMLINK_CODE, Request;
    PATH_NOT_UTF8 = PATH_NOT_UTF8_CODE, Request;
    VARIABLE_KEY_INVALID = VARIABLE_KEY_INVALID_CODE, Request;
    VARIABLE_KEY_DUPLICATE = VARIABLE_KEY_DUPLICATE_CODE, Request;
    VARIABLE_VALUE_INVALID = VARIABLE_VALUE_INVALID_CODE, Request;
    FORMULA_NAME_REQUIRED = FORMULA_NAME_REQUIRED_CODE, Request;
    POUR_AUTH_REQUIRED = POUR_AUTH_REQUIRED_CODE, Request;
    POUR_AUTH_INVALID = POUR_AUTH_INVALID_CODE, Request;
    BD_UNAVAILABLE = BD_UNAVAILABLE_CODE, Execution, Validate;
    BD_CAPTURE_FAILED = BD_CAPTURE_FAILED_CODE, Execution, Validate;
    PROCESS_ARGUMENT_INVALID = PROCESS_ARGUMENT_INVALID_CODE, Execution, Validate;
    PROCESS_OUTPUT_LIMIT = PROCESS_OUTPUT_LIMIT_CODE, Execution;
    RENDER_FAILED = RENDER_FAILED_CODE, Execution, Render;
    COOK_FAILED = COOK_FAILED_CODE, Execution, Validate;
    WHERE_FAILED = WHERE_FAILED_CODE, Execution, ResolveActiveRegistry;
    FORMULA_OUTSIDE_ACTIVE_REGISTRY = FORMULA_OUTSIDE_ACTIVE_REGISTRY_CODE, Execution, ResolveActiveRegistry;
    FORMULA_REGISTRY_AMBIGUOUS = FORMULA_REGISTRY_AMBIGUOUS_CODE, Execution, ResolveActiveRegistry;
    PREVIEW_POUR_FAILED = PREVIEW_POUR_FAILED_CODE, Execution, PreviewPour;
    POUR_FAILED = POUR_FAILED_CODE, Execution, Pour;
    GRAPH_PARENT_NOT_FOUND = GRAPH_PARENT_NOT_FOUND_CODE, Execution;
    GRAPH_ID_INVALID = GRAPH_ID_INVALID_CODE, Execution, Validate;
    GRAPH_SCOPE_MISMATCH = GRAPH_SCOPE_MISMATCH_CODE, Execution;
    GRAPH_FORMULA_UNSUPPORTED = GRAPH_FORMULA_UNSUPPORTED_CODE, Execution;
    GRAPH_RELATION_INVALID = GRAPH_RELATION_INVALID_CODE, Execution;
    GRAPH_CONFLICT = GRAPH_CONFLICT_CODE, Execution;
    GRAPH_PLAN_CHANGED = GRAPH_CONFLICT_CODE, Execution, Repour;
    GRAPH_EDGE_CONFLICT = GRAPH_EDGE_CONFLICT_CODE, Execution;
    GRAPH_EDGE_MISSING = GRAPH_EDGE_MISSING_CODE, Execution;
    GRAPH_READ_FAILED = GRAPH_READ_FAILED_CODE, Execution;
    GRAPH_DIRTY = GRAPH_DIRTY_CODE, Execution, Repour;
    GRAPH_DIRTY_UNKNOWN = GRAPH_DIRTY_UNKNOWN_CODE, Execution, Repour;
    GRAPH_APPLY_PARTIAL = GRAPH_APPLY_PARTIAL_CODE, Execution, Repour;
    GRAPH_APPLY_FAILED = GRAPH_APPLY_FAILED_CODE, Execution;
    GRAPH_APPLY_UNCONFIRMED = GRAPH_APPLY_UNCONFIRMED_CODE, Execution;
}

/// Whether a [`BeadComposeError`] rejects the request or reports an execution
/// failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BeadErrorClass {
    /// The request is malformed or not permitted; nothing ran (CLI exit 3).
    Request,
    /// A stage failed while executing a valid request (CLI exit 2).
    Execution,
}

wire_enum! {
    /// Closed wire vocabulary for `GraphRelationInvalidReason` (ADR-0023).
    #[non_exhaustive]
    pub enum GraphRelationInvalidReason {
        /// The `unknown_step` refusal reason.
        UnknownStep = "unknown_step",
        /// The `self_edge` refusal reason.
        SelfEdge = "self_edge",
        /// The `no_step` refusal reason.
        NoStep = "no_step",
        /// The `duplicate` refusal reason.
        Duplicate = "duplicate",
        /// The `parent_pair` refusal reason.
        ParentPair = "parent_pair",
        /// The `bead_not_found` refusal reason.
        BeadNotFound = "bead_not_found",
        /// The `registry_pour` refusal reason.
        RegistryPour = "registry_pour",
    }
}

wire_enum! {
    /// Closed reason vocabulary for invalid formula relation-rule sidecars.
    pub enum RelationRuleInvalidReason {
        /// The sidecar could not be read or decoded.
        SidecarInvalid = "sidecar_invalid",
        /// An option selector is required and has no default.
        OptionRequired = "option_required",
        /// The selected option is not declared by the sidecar.
        UnknownOption = "unknown_option",
        /// A referenced variable was not supplied.
        VariableMissing = "variable_missing",
        /// A scalar placeholder received an array or object.
        VariableNotScalar = "variable_not_scalar",
        /// An `each` variable was not a list of strings.
        EachNotList = "each_not_list",
        /// A format placeholder is malformed or used outside its context.
        PlaceholderInvalid = "placeholder_invalid",
    }
}

wire_enum! {
    /// Closed wire vocabulary for `GraphFormulaUnsupportedReason` (ADR-0023).
    #[non_exhaustive]
    pub enum GraphFormulaUnsupportedReason {
        /// The `not_utf8` refusal reason.
        NotUtf8 = "not_utf8",
        /// The `vars_declared` refusal reason.
        VarsDeclared = "vars_declared",
        /// The `bead_variables_set` refusal reason.
        BeadVariablesSet = "bead_variables_set",
        /// The `composition` refusal reason.
        Composition = "composition",
        /// The `unknown_key` refusal reason.
        UnknownKey = "unknown_key",
        /// The `step_construct` refusal reason.
        StepConstruct = "step_construct",
        /// The `reserved_metadata` refusal reason.
        ReservedMetadata = "reserved_metadata",
        /// The `label_comma` refusal reason.
        LabelComma = "label_comma",
        /// The `step_graph` refusal reason.
        StepGraph = "step_graph",
    }
}

fn unconfirmed_apply_reconcile(ids: &[BeadId]) -> String {
    if ids.is_empty() {
        return String::from("find the molecule with bd list and reconcile before pouring again");
    }
    let ids = ids
        .iter()
        .map(|id| shell_quote(id.as_str()))
        .collect::<Vec<_>>()
        .join(" ");
    format!("reconcile with bd show {ids} before pouring again")
}

/// Return shell-safe repair commands in the same order as the missing edges.
#[must_use]
pub fn missing_edge_commands(edges: &[MissingEdge]) -> Vec<String> {
    edges
        .iter()
        .map(|edge| {
            format!(
                "bd dep add {} {} --type {}",
                shell_quote(edge.from.as_str()),
                shell_quote(edge.to.as_str()),
                shell_quote(&edge.kind.to_string())
            )
        })
        .collect()
}
fn joined_missing_edge_commands(edges: &[MissingEdge]) -> String {
    missing_edge_commands(edges).join("; ")
}
