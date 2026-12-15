//! Stable Beads composition failures.

#[cfg(test)]
mod code_table_tests;
mod presentation;

pub use crate::revision::GraphConflictReason;
pub use presentation::shell_quote;
pub use sc_composer::escape_human_text;

use std::fmt::{Display, Write as _};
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
        messages::GRAPH_ID_FIELD_RULES[self as usize]
    }
}
pub(crate) fn graph_apply_recovery(command: &[String]) -> &'static str {
    if command.is_empty() {
        messages::APPLY_RECOVERY_LOCAL
    } else if command.iter().any(|arg| arg == "--dry-run") {
        messages::APPLY_RECOVERY_DRY_RUN
    } else {
        messages::APPLY_RECOVERY_RERUN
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
    RequestReadFailed {
        /// Request path supplied by the caller.
        path: PathBuf,
        /// Native I/O error, retaining its kind and operating-system context.
        source: std::io::Error,
    },
    /// The JSON request did not deserialize into the versioned contract.
    RequestDeserializationFailed {
        /// Serializer diagnostic retained for callers and logs.
        message: String,
    },
    /// The direct-pour arguments do not describe a valid operation.
    DirectRequestInvalid {
        /// Explanation of the invalid arguments.
        message: String,
    },
    /// Direct-pour private staging could not be created or resolved.
    DirectStagingFailed {
        /// Path being prepared.
        path: PathBuf,
        /// Underlying failure.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A direct-pour source could not be located or resolved.
    DirectSourceFailed {
        /// Requested formula path.
        path: PathBuf,
        /// Underlying failure.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A direct-pour source snapshot could not be captured or written.
    DirectSnapshotFailed {
        /// Source or destination path involved in the failure.
        path: PathBuf,
        /// Underlying failure.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A relation endpoint omitted its recognized step or bead prefix.
    RelationEndpointInvalid {
        /// Endpoint string with an unrecognized or missing prefix.
        value: String,
    },
    /// A formula relation-rule sidecar could not be read or expanded.
    RelationRuleInvalid {
        /// Sidecar path.
        path: PathBuf,
        /// Stable machine-readable failure reason.
        reason: RelationRuleInvalidReason,
        /// Human-readable context for the refusal.
        detail: String,
    },
    /// The request selected an unsupported protocol schema.
    UnknownSchema {
        /// Unsupported schema value supplied by the caller.
        actual: String,
    },
    /// A formula path was not a regular file.
    FormulaPathNotFile {
        /// Path that did not resolve to a regular file.
        path: PathBuf,
    },
    /// A formula path has an unsupported extension.
    FormulaExtensionUnsupported {
        /// Path whose formula extension is unsupported.
        path: PathBuf,
    },
    /// A template path could not be normalized safely.
    TemplatePathInvalid {
        /// Template path that could not be normalized safely.
        path: PathBuf,
        /// Underlying filesystem failure, when normalization reached the filesystem.
        #[source]
        source: Option<Box<std::io::Error>>,
    },
    /// The rendered-formula output path could not be normalized.
    OutputPathInvalid {
        /// Output path supplied by the request.
        path: PathBuf,
        /// Rule that the output path failed.
        rule: String,
    },
    /// The graph-plan output path cannot be written safely.
    GraphPlanPathInvalid {
        /// Graph plan path derived beside the rendered formula.
        path: PathBuf,
        /// Rule that the graph plan path failed.
        rule: String,
    },
    /// A template path escaped the working directory.
    TemplateOutsideWorkingDirectory {
        /// Canonical template path outside the configured working directory.
        path: PathBuf,
    },
    /// A rendered output path escaped the working directory.
    OutputOutsideWorkingDirectory {
        /// Canonical ordinary output path outside the configured working directory.
        path: PathBuf,
    },
    /// The final output path is a symbolic link and cannot be written safely.
    OutputPathSymlink {
        /// Final output path that resolved to a symbolic link.
        path: PathBuf,
    },
    /// A direct-Rust request supplied a path that cannot be represented in a
    /// direct UTF-8 `bd` argument.
    PathNotUtf8 {
        /// Non-UTF-8 request path rejected before rendering or process launch.
        path: PathBuf,
    },
    /// A Beads variable key is malformed.
    BeadVariableKeyInvalid {
        /// Malformed runtime-variable key.
        key: String,
    },
    /// A Beads variable key was supplied more than once.
    BeadVariableKeyDuplicate {
        /// Duplicate runtime-variable key.
        key: String,
    },
    /// A Beads variable value contains a byte that cannot be passed in argv.
    BeadVariableValueInvalid {
        /// Runtime-variable key whose value was rejected.
        key: String,
        /// Rejected runtime-variable value, rendered with escapes for control bytes.
        value: String,
    },
    /// Preview or persistent pour omitted the formula name.
    FormulaNameRequired,
    /// Persistent pour omitted the required authorization sentinel.
    PourAuthorizationRequired,
    /// Persistent pour supplied an unsupported authorization value.
    PourAuthorizationInvalid,
    /// The configured `bd` executable could not be started.
    BdUnavailable {
        /// Configured executable that could not be started.
        executable: PathBuf,
    },
    /// The process started but output capture or waiting failed.
    ProcessCaptureFailed {
        /// Executable that started.
        executable: PathBuf,
        /// Underlying capture or wait failure.
        #[source]
        source: Box<std::io::Error>,
    },
    /// A process argument could not be represented by the operating system.
    ProcessArgumentInvalid {
        /// Configured executable receiving the invalid argument.
        executable: PathBuf,
        /// Operating-system diagnostic describing the invalid argument.
        message: String,
    },
    /// A `bd` stage exceeded the per-stream output capture policy.
    ProcessOutputLimitExceeded {
        /// Stage whose child process exceeded the capture bound.
        stage: BeadStage,
        /// Per-stream hard output capture limit in bytes.
        limit_bytes: usize,
    },
    /// Formula rendering failed before Beads validation.
    RenderFailed {
        /// Rendering failure details retained for diagnostics.
        message: String,
    },
    /// `bd cook --dry-run` failed.
    CookFailed {
        /// Exit status returned by `bd cook`, if it started.
        exit_status: Option<i32>,
        /// Short diagnostic returned by `bd cook` or its output parser.
        cause: String,
    },
    /// `bd where --json` failed or returned unusable output.
    ActiveRegistryResolutionFailed {
        /// Exit status returned by `bd where`, if it started.
        exit_status: Option<i32>,
        /// Original discovery failure, when one is available.
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },
    /// The rendered formula did not belong to the active registry.
    FormulaOutsideActiveRegistry {
        /// Rendered formula path outside the active Beads registry.
        path: PathBuf,
    },
    /// Both TOML and JSON formulas exist for the requested name.
    FormulaRegistryAmbiguous {
        /// Formula name with both TOML and JSON entries in the active registry.
        formula_name: String,
    },
    /// `bd mol pour --dry-run` failed.
    PreviewPourFailed {
        /// Exit status returned by preview `bd mol pour`, if it started.
        exit_status: Option<i32>,
    },
    /// Authorized persistent `bd mol pour` failed.
    PourFailed {
        /// Exit status returned by persistent `bd mol pour`, if it started.
        exit_status: Option<i32>,
    },
    /// `ParentNotFound` condition from ADR-0023.
    GraphParentNotFound {
        /// Missing parent.
        parent: BeadId,
    },
    /// `IdInvalid` condition from ADR-0023.
    GraphIdInvalid {
        /// Invalid identifier field.
        field: GraphIdField,
        /// Rejected value.
        value: String,
    },
    /// `ScopeMismatch` condition from ADR-0023.
    GraphScopeMismatch {
        /// Mismatched scope field.
        field: GraphIdField,
        /// Conflicting value.
        value: String,
    },
    /// `FormulaUnsupported` condition from ADR-0023.
    GraphFormulaUnsupported {
        /// Unsupported construct.
        reason: GraphFormulaUnsupportedReason,
    },
    /// `RelationInvalid` condition from ADR-0023.
    GraphRelationInvalid {
        /// Zero-based relation index.
        index: usize,
        /// Relation rejection reason.
        reason: GraphRelationInvalidReason,
    },
    /// The existing graph differs from the requested pour.
    GraphPlanChanged {
        /// Conflict reason.
        reason: GraphConflictReason,
        /// Observed differences.
        changes: Vec<crate::revision::GraphChange>,
    },
    /// The database contains uncommitted changes.
    GraphDirty,
    /// The database cleanliness could not be determined.
    GraphDirtyUnknown {
        /// Stable code of the failed probe or response parsing error.
        cause_code: String,
        /// Why the bd probe failed.
        cause: String,
    },
    /// Revision stopped after one or more operations.
    GraphApplyPartial {
        /// Confirmed and remaining work.
        details: Box<crate::revision::GraphApplyPartial>,
    },
    /// `Conflict` condition from ADR-0023.
    GraphConflict {
        /// Conflicting planned bead.
        id: BeadId,
        /// Ownership conflict reason.
        reason: GraphConflictReason,
    },
    /// `EdgeConflict` condition from ADR-0023.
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
    GraphEdgeMissing {
        /// Non-empty missing edges in plan order; repair each before retrying.
        edges: Vec<MissingEdge>,
    },
    /// `ReadFailed` condition from ADR-0023.
    GraphReadFailed {
        /// Attempted bd argv.
        command: Vec<String>,
        /// Exit status, or None when killed by a signal.
        status: Option<i32>,
        /// Short diagnostic for the process, parse, or response-shape failure.
        cause: String,
    },
    /// `ApplyFailed` condition from ADR-0023.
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
        messages::NO_DIAGNOSTIC.to_owned()
    } else {
        cause
    }
}

impl BeadComposeError {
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
    pub(crate) const fn spec(&self) -> BeadCode {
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

/// One row of the `BEADS_*` table: the code, class, stage, message template
/// and recovery hint of one [`BeadComposeError`] condition. Two conditions
/// share a code with different rows (`GRAPH_PLAN_PATH_INVALID`,
/// `GRAPH_PLAN_CHANGED`). Templates name their fields as `{field}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BeadCode {
    pub(crate) code: &'static str,
    pub(crate) class: BeadErrorClass,
    /// `None` before any stage ran; a process output limit uses its own stage.
    pub(crate) stage: Option<BeadStage>,
    pub(crate) message: &'static str,
    pub(crate) recovery: Option<&'static str>,
}

mod codes;
pub(crate) mod messages;

/// Fill each `{name}` in a table template from `args`; an unknown or
/// unterminated placeholder is kept verbatim.
pub(crate) fn fill(template: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, tail)) = rest.split_once('{') {
        out.push_str(before);
        let Some((name, after)) = tail.split_once('}') else {
            out.push('{');
            rest = tail;
            break;
        };
        match args.iter().find(|(key, _)| *key == name) {
            // String formatting is infallible.
            Some((_, value)) => drop(write!(out, "{value}")),
            None => drop(write!(out, "{{{name}}}")),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `fill!(template, name = value, other)` fills `{name}` and `{other}`; a
/// bare name takes the binding of that name.
macro_rules! fill {
    ($m:expr $(, $key:ident $(= $value:expr)?)*) => {
        fill($m, &[$((stringify!($key), &fill!(@arg $key $(= $value)?))),*])
    };
    (@arg $key:ident) => { $key };
    (@arg $key:ident = $value:expr) => { $value };
}

impl Display for BeadComposeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let m = self.spec().message;
        let text = match self {
            Self::CleanupFailed { error, .. } => return error.fmt(f),
            Self::RequestReadFailed { path, source } => fill!(m, path = path.display(), source),
            Self::DirectStagingFailed { path, source }
            | Self::DirectSourceFailed { path, source }
            | Self::DirectSnapshotFailed { path, source } => {
                fill!(m, path = path.display(), source)
            }
            Self::RequestDeserializationFailed { message: value }
            | Self::DirectRequestInvalid { message: value }
            | Self::RenderFailed { message: value }
            | Self::UnknownSchema { actual: value }
            | Self::RelationEndpointInvalid { value }
            | Self::BeadVariableKeyInvalid { key: value }
            | Self::BeadVariableKeyDuplicate { key: value }
            | Self::FormulaRegistryAmbiguous {
                formula_name: value,
            } => fill!(m, value),
            Self::RelationRuleInvalid {
                path,
                reason,
                detail,
            } => {
                fill!(m, path = path.display(), reason, detail)
            }
            Self::FormulaPathNotFile { path }
            | Self::FormulaExtensionUnsupported { path }
            | Self::TemplatePathInvalid { path, .. }
            | Self::TemplateOutsideWorkingDirectory { path }
            | Self::OutputOutsideWorkingDirectory { path }
            | Self::OutputPathSymlink { path }
            | Self::PathNotUtf8 { path }
            | Self::FormulaOutsideActiveRegistry { path }
            | Self::BdUnavailable { executable: path } => fill!(m, path = path.display()),
            Self::OutputPathInvalid { path, rule } | Self::GraphPlanPathInvalid { path, rule } => {
                fill!(m, path = path.display(), rule)
            }
            Self::BeadVariableValueInvalid { key, value } => {
                fill!(m, key, value = format!("{value:?}"))
            }
            Self::ProcessCaptureFailed { executable, source } => {
                fill!(m, executable = executable.display(), source)
            }
            Self::ProcessArgumentInvalid {
                executable,
                message,
            } => {
                fill!(m, executable = executable.display(), message)
            }
            Self::ProcessOutputLimitExceeded { stage, limit_bytes } => {
                fill!(m, stage = format!("{stage:?}"), limit_bytes)
            }
            Self::CookFailed { cause, .. } | Self::GraphDirtyUnknown { cause, .. } => {
                fill!(m, cause)
            }
            _ => self.graph_text(m),
        };
        f.write_str(&text)
    }
}

impl BeadComposeError {
    /// Fill the template of a graph condition.
    fn graph_text(&self, m: &str) -> String {
        match self {
            Self::GraphParentNotFound { parent } => fill!(m, parent),
            Self::GraphIdInvalid { field, value } | Self::GraphScopeMismatch { field, value } => {
                fill!(m, field, value, rule = field.rule())
            }
            Self::GraphFormulaUnsupported { reason } => fill!(m, reason),
            Self::GraphRelationInvalid { index, reason } => fill!(m, index, reason),
            Self::GraphPlanChanged { reason, changes } => {
                fill!(
                    m,
                    reason,
                    changes = crate::revision::change_summary(changes)
                )
            }
            Self::GraphApplyPartial { details } => fill!(m, details),
            Self::GraphConflict { id, reason } => fill!(m, id, reason),
            Self::GraphEdgeConflict {
                from,
                to,
                existing,
                requested,
            } => {
                fill!(m, from, to, existing, requested)
            }
            Self::GraphEdgeMissing { edges } => {
                fill!(m, commands = missing_edge_commands(edges).join("; "))
            }
            Self::GraphReadFailed {
                command,
                status,
                cause,
            }
            | Self::GraphApplyFailed {
                command,
                status,
                cause,
            } => fill!(
                m,
                command = format!("{command:?}"),
                status = format!("{status:?}"),
                cause,
                recovery = graph_apply_recovery(command)
            ),
            Self::GraphApplyUnconfirmed {
                command,
                cause,
                ids,
            } => {
                fill!(
                    m,
                    command = format!("{command:?}"),
                    cause,
                    reconcile = unconfirmed_apply_reconcile(ids)
                )
            }
            _ => m.to_owned(),
        }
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
        return messages::RECONCILE_NO_IDS.to_owned();
    }
    let ids = ids
        .iter()
        .map(|id| shell_quote(id.as_str()))
        .collect::<Vec<_>>()
        .join(" ");
    fill(messages::RECONCILE_IDS, &[("ids", &ids)])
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
