//! Stable Beads composition failures.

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

/// One row of the `BEADS_*` code table: a stable code and the class and stage
/// every condition reporting it carries. Two conditions may share a code
/// (`GRAPH_PLAN_PATH_INVALID`, `GRAPH_PLAN_CHANGED`) with their own row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BeadCode {
    /// Stable protocol code.
    pub code: &'static str,
    /// Request rejection, execution failure, or adapter-level failure.
    pub class: BeadErrorClass,
    /// Stage of the condition, or `None` before any stage ran. A process
    /// output limit takes its stage from the error instead.
    pub stage: Option<BeadStage>,
}

macro_rules! bead_codes {
    (@stage) => { None };
    (@stage $stage:ident) => { Some(BeadStage::$stage) };
    ($($name:ident = $code:literal, $class:ident $(, $stage:ident)?;)*) => {
        impl BeadCode {
            $(
                #[doc = concat!("`", $code, "`.")]
                pub const $name: Self = Self {
                    code: $code,
                    class: BeadErrorClass::$class,
                    stage: bead_codes!(@stage $($stage)?),
                };
            )*
            /// Every row, in registry order.
            pub const ALL: &'static [Self] = &[$(Self::$name),*];
        }
    };
}

bead_codes! {
    REQUEST_READ_FAILED = "BEADS_REQUEST_READ_FAILED", Request;
    DIRECT_REQUEST_INVALID = "BEADS_DIRECT_REQUEST_INVALID", Request;
    DIRECT_STAGING_FAILED = "BEADS_DIRECT_STAGING_FAILED", Execution;
    DIRECT_SOURCE_FAILED = "BEADS_DIRECT_SOURCE_FAILED", Execution;
    DIRECT_SNAPSHOT_FAILED = "BEADS_DIRECT_SNAPSHOT_FAILED", Execution;
    REQUEST_DESERIALIZATION_FAILED = "BEADS_REQUEST_DESERIALIZATION_FAILED", Request;
    RELATION_ENDPOINT_INVALID = "BEADS_RELATION_ENDPOINT_INVALID", Request;
    RELATION_RULE_INVALID = "BEADS_RELATION_RULE_INVALID", Request;
    UNKNOWN_SCHEMA = "BEADS_UNKNOWN_SCHEMA", Request;
    FORMULA_NOT_FILE = "BEADS_FORMULA_NOT_FILE", Request;
    FORMULA_EXTENSION_UNSUPPORTED = "BEADS_FORMULA_EXTENSION_UNSUPPORTED", Request;
    TEMPLATE_PATH_INVALID = "BEADS_TEMPLATE_PATH_INVALID", Request;
    OUTPUT_PATH_INVALID = "BEADS_OUTPUT_PATH_INVALID", Request;
    GRAPH_PLAN_PATH_INVALID = "BEADS_OUTPUT_PATH_INVALID", Execution, Repour;
    TEMPLATE_OUTSIDE_WORKING_DIR = "BEADS_TEMPLATE_OUTSIDE_WORKING_DIR", Request;
    OUTPUT_OUTSIDE_WORKING_DIR = "BEADS_OUTPUT_OUTSIDE_WORKING_DIR", Request;
    OUTPUT_PATH_SYMLINK = "BEADS_OUTPUT_PATH_SYMLINK", Request;
    PATH_NOT_UTF8 = "BEADS_PATH_NOT_UTF8", Request;
    VARIABLE_KEY_INVALID = "BEADS_VARIABLE_KEY_INVALID", Request;
    VARIABLE_KEY_DUPLICATE = "BEADS_VARIABLE_KEY_DUPLICATE", Request;
    VARIABLE_VALUE_INVALID = "BEADS_VARIABLE_VALUE_INVALID", Request;
    FORMULA_NAME_REQUIRED = "BEADS_FORMULA_NAME_REQUIRED", Request;
    POUR_AUTH_REQUIRED = "BEADS_POUR_AUTH_REQUIRED", Request;
    POUR_AUTH_INVALID = "BEADS_POUR_AUTH_INVALID", Request;
    BD_UNAVAILABLE = "BEADS_BD_UNAVAILABLE", Execution, Validate;
    BD_CAPTURE_FAILED = "BEADS_BD_CAPTURE_FAILED", Execution, Validate;
    PROCESS_ARGUMENT_INVALID = "BEADS_PROCESS_ARGUMENT_INVALID", Execution, Validate;
    PROCESS_OUTPUT_LIMIT = "BEADS_PROCESS_OUTPUT_LIMIT", Execution;
    RENDER_FAILED = "BEADS_RENDER_FAILED", Execution, Render;
    COOK_FAILED = "BEADS_COOK_FAILED", Execution, Validate;
    WHERE_FAILED = "BEADS_WHERE_FAILED", Execution, ResolveActiveRegistry;
    FORMULA_OUTSIDE_ACTIVE_REGISTRY = "BEADS_FORMULA_OUTSIDE_ACTIVE_REGISTRY", Execution, ResolveActiveRegistry;
    FORMULA_REGISTRY_AMBIGUOUS = "BEADS_FORMULA_REGISTRY_AMBIGUOUS", Execution, ResolveActiveRegistry;
    PREVIEW_POUR_FAILED = "BEADS_PREVIEW_POUR_FAILED", Execution, PreviewPour;
    POUR_FAILED = "BEADS_POUR_FAILED", Execution, Pour;
    GRAPH_PARENT_NOT_FOUND = "BEADS_GRAPH_PARENT_NOT_FOUND", Execution;
    GRAPH_ID_INVALID = "BEADS_GRAPH_ID_INVALID", Execution, Validate;
    GRAPH_SCOPE_MISMATCH = "BEADS_GRAPH_SCOPE_MISMATCH", Execution;
    GRAPH_FORMULA_UNSUPPORTED = "BEADS_GRAPH_FORMULA_UNSUPPORTED", Execution;
    GRAPH_RELATION_INVALID = "BEADS_GRAPH_RELATION_INVALID", Execution;
    GRAPH_CONFLICT = "BEADS_GRAPH_CONFLICT", Execution;
    GRAPH_PLAN_CHANGED = "BEADS_GRAPH_CONFLICT", Execution, Repour;
    GRAPH_EDGE_CONFLICT = "BEADS_GRAPH_EDGE_CONFLICT", Execution;
    GRAPH_EDGE_MISSING = "BEADS_GRAPH_EDGE_MISSING", Execution;
    GRAPH_READ_FAILED = "BEADS_GRAPH_READ_FAILED", Execution;
    GRAPH_DIRTY = "BEADS_GRAPH_DIRTY", Execution, Repour;
    GRAPH_DIRTY_UNKNOWN = "BEADS_GRAPH_DIRTY_UNKNOWN", Execution, Repour;
    GRAPH_APPLY_PARTIAL = "BEADS_GRAPH_APPLY_PARTIAL", Execution, Repour;
    GRAPH_APPLY_FAILED = "BEADS_GRAPH_APPLY_FAILED", Execution;
    GRAPH_APPLY_UNCONFIRMED = "BEADS_GRAPH_APPLY_UNCONFIRMED", Execution;
    RECEIPT_DESERIALIZATION_FAILED = "BEADS_RECEIPT_DESERIALIZATION_FAILED", Adapter;
    OUTPUT_SERIALIZATION_FAILED = "BEADS_OUTPUT_SERIALIZATION_FAILED", Adapter;
}

impl BeadComposeError {
    /// Return this condition's row of the [`BeadCode`] table.
    #[must_use]
    pub const fn spec(&self) -> BeadCode {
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
    /// failure while executing it.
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
    /// An adapter could not convert a value it returns; no `BeadComposeError` has it.
    Adapter,
}

impl BeadErrorClass {
    /// CLI exit status for this class.
    #[must_use]
    pub const fn exit_status(self) -> i32 {
        match self {
            Self::Request => 3,
            Self::Execution | Self::Adapter => 2,
        }
    }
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
