//! Stable Beads composition failures.

mod presentation;

pub use crate::revision::GraphConflictReason;
pub use presentation::{escape_human_text, shell_quote};

use std::io;
use std::path::PathBuf;

use thiserror::Error;

use crate::contract::{BeadId, BeadStage, GraphDependencyType, MissingEdge, wire_enum};
use serde::{Deserialize, Serialize};

pub(crate) fn process_output_diagnostic(output: &crate::ProcessOutput) -> &str {
    if output.stderr.trim().is_empty() {
        &output.stdout
    } else {
        &output.stderr
    }
}

pub(crate) fn spawn_error(
    stage: BeadStage,
    executable: PathBuf,
    error: &io::Error,
    present_message: impl FnOnce(&str) -> String,
) -> BeadComposeError {
    if let Some(limit_bytes) = crate::runner::output_limit_bytes(error) {
        BeadComposeError::ProcessOutputLimitExceeded { stage, limit_bytes }
    } else if error.kind() == io::ErrorKind::InvalidInput {
        BeadComposeError::ProcessArgumentInvalid {
            executable,
            message: present_message(&error.to_string()),
        }
    } else {
        BeadComposeError::BdUnavailable { executable }
    }
}

wire_enum! {
    (value)
    /// Closed wire vocabulary for graph identifier and scope fields (ADR-0023).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum GraphIdField {
        /// A bead identifier.
        Bead => "bead",
        /// An attachment reference.
        Ref => "ref",
        /// A formula step identifier.
        Step => "step",
        /// A content digest.
        Digest => "digest",
        /// A formula name.
        Formula => "formula",
        /// A dependency type token.
        DependencyType => "dependency_type",
        /// The top-level attachment parent.
        Parent => "parent",
    }
}

impl std::fmt::Display for GraphIdField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

pub(crate) fn graph_id_rule(field: GraphIdField) -> &'static str {
    match field {
        GraphIdField::Bead => {
            "bead ids are non-empty and contain no whitespace or control characters"
        }
        GraphIdField::Ref => "ref is [A-Za-z0-9_-]{1,32}",
        GraphIdField::Step => "step is [A-Za-z0-9_]{1,64}; hyphens are forbidden",
        GraphIdField::Digest => "digest is sha256: plus exactly 64 lowercase hex digits",
        GraphIdField::Formula => {
            "formula contains ASCII letters, digits, underscores, dots and hyphens; no leading dot/hyphen or consecutive dots"
        }
        GraphIdField::DependencyType => {
            "dependency_type starts with an ASCII letter followed by ASCII letters, digits, underscores or hyphens"
        }
        GraphIdField::Parent => {
            "parent bead id must be non-empty and contain no whitespace or control characters"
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
/// // Listing every variant without a wildcard arm does not compile.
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
        rule = graph_id_rule(*.field)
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
    #[error("graph edges missing; repair then retry: {}", missing_edge_commands(.edges))]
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

macro_rules! declare_error_code {
    (define $name:ident = $code:literal) => {
        #[doc = concat!("Stable protocol code: ", $code, ".")]
        pub const $name: &'static str = $code;
    };
    (alias $name:ident = $code:literal) => {};
}
macro_rules! error_metadata {
    (
        graph {
            $(
                $graph_declaration:ident $graph_constant:ident = $graph_code:literal;
                $graph_pattern:pat => $graph_stage:expr, $graph_class:expr;
            )+
        }
        other {
            $(
                $other_declaration:ident $other_constant:ident = $other_code:literal;
                $other_pattern:pat => $other_stage:expr, $other_class:expr;
            )+
        }
    ) => {
        impl BeadComposeError {
            $(declare_error_code!($graph_declaration $graph_constant = $graph_code);)+
            $(declare_error_code!($other_declaration $other_constant = $other_code);)+
            /// ADR-0023 graph error codes in contract order.
            pub const GRAPH_CODES: &'static [&'static str] = &[
                $(Self::$graph_constant),+
            ];
            /// Return the stage this error belongs to, or no stage before execution.
            #[must_use]
            pub const fn stage(&self) -> Option<BeadStage> {
                match self {
                    $($graph_pattern => $graph_stage,)+
                    $($other_pattern => $other_stage,)+
                }
            }
            /// Return whether this error rejects the request or reports execution failure.
            #[must_use]
            pub const fn class(&self) -> BeadErrorClass {
                match self {
                    $($graph_pattern => { let _: Option<BeadStage> = $graph_stage; $graph_class },)+
                    $($other_pattern => { let _: Option<BeadStage> = $other_stage; $other_class },)+
                }
            }
            /// Return the stable protocol code for this condition.
            #[must_use]
            pub const fn code(&self) -> &'static str {
                match self {
                    $($graph_pattern => { let _: Option<BeadStage> = $graph_stage; Self::$graph_constant },)+
                    $($other_pattern => { let _: Option<BeadStage> = $other_stage; Self::$other_constant },)+
                }
            }
        }
    };
}

error_metadata! {
    graph {
        define GRAPH_PARENT_NOT_FOUND_CODE = "BEADS_GRAPH_PARENT_NOT_FOUND";
        Self::GraphParentNotFound { .. } => None, BeadErrorClass::Execution;
        define GRAPH_ID_INVALID_CODE = "BEADS_GRAPH_ID_INVALID";
        Self::GraphIdInvalid { .. } => Some(BeadStage::Validate), BeadErrorClass::Execution;
        define GRAPH_SCOPE_MISMATCH_CODE = "BEADS_GRAPH_SCOPE_MISMATCH";
        Self::GraphScopeMismatch { .. } => None, BeadErrorClass::Execution;
        define GRAPH_FORMULA_UNSUPPORTED_CODE = "BEADS_GRAPH_FORMULA_UNSUPPORTED";
        Self::GraphFormulaUnsupported { .. } => None, BeadErrorClass::Execution;
        define GRAPH_RELATION_INVALID_CODE = "BEADS_GRAPH_RELATION_INVALID";
        Self::GraphRelationInvalid { .. } => None, BeadErrorClass::Execution;
        define GRAPH_CONFLICT_CODE = "BEADS_GRAPH_CONFLICT";
        Self::GraphConflict { .. } => None, BeadErrorClass::Execution;
        define GRAPH_EDGE_CONFLICT_CODE = "BEADS_GRAPH_EDGE_CONFLICT";
        Self::GraphEdgeConflict { .. } => None, BeadErrorClass::Execution;
        define GRAPH_EDGE_MISSING_CODE = "BEADS_GRAPH_EDGE_MISSING";
        Self::GraphEdgeMissing { .. } => None, BeadErrorClass::Execution;
        define GRAPH_READ_FAILED_CODE = "BEADS_GRAPH_READ_FAILED";
        Self::GraphReadFailed { .. } => None, BeadErrorClass::Execution;
        define GRAPH_APPLY_FAILED_CODE = "BEADS_GRAPH_APPLY_FAILED";
        Self::GraphApplyFailed { .. } => None, BeadErrorClass::Execution;
        define GRAPH_APPLY_UNCONFIRMED_CODE = "BEADS_GRAPH_APPLY_UNCONFIRMED";
        Self::GraphApplyUnconfirmed { .. } => None, BeadErrorClass::Execution;
    }
    other {
        alias GRAPH_CONFLICT_CODE = "BEADS_GRAPH_CONFLICT";
        Self::GraphPlanChanged { .. } => Some(BeadStage::Repour), BeadErrorClass::Execution;
        define REQUEST_READ_FAILED_CODE = "BEADS_REQUEST_READ_FAILED";
        Self::RequestReadFailed { .. } => None, BeadErrorClass::Request;
        define REQUEST_DESERIALIZATION_FAILED_CODE = "BEADS_REQUEST_DESERIALIZATION_FAILED";
        Self::RequestDeserializationFailed { .. } => None, BeadErrorClass::Request;
        define DIRECT_REQUEST_INVALID_CODE = "BEADS_DIRECT_REQUEST_INVALID";
        Self::DirectRequestInvalid { .. } => None, BeadErrorClass::Request;
        define DIRECT_STAGING_FAILED_CODE = "BEADS_DIRECT_STAGING_FAILED";
        Self::DirectStagingFailed { .. } => None, BeadErrorClass::Execution;
        define DIRECT_SOURCE_FAILED_CODE = "BEADS_DIRECT_SOURCE_FAILED";
        Self::DirectSourceFailed { .. } => None, BeadErrorClass::Execution;
        define DIRECT_SNAPSHOT_FAILED_CODE = "BEADS_DIRECT_SNAPSHOT_FAILED";
        Self::DirectSnapshotFailed { .. } => None, BeadErrorClass::Execution;
        define RELATION_ENDPOINT_INVALID_CODE = "BEADS_RELATION_ENDPOINT_INVALID";
        Self::RelationEndpointInvalid { .. } => None, BeadErrorClass::Request;
        define UNKNOWN_SCHEMA_CODE = "BEADS_UNKNOWN_SCHEMA";
        Self::UnknownSchema { .. } => None, BeadErrorClass::Request;
        define FORMULA_NOT_FILE_CODE = "BEADS_FORMULA_NOT_FILE";
        Self::FormulaPathNotFile { .. } => None, BeadErrorClass::Request;
        define FORMULA_EXTENSION_UNSUPPORTED_CODE = "BEADS_FORMULA_EXTENSION_UNSUPPORTED";
        Self::FormulaExtensionUnsupported { .. } => None, BeadErrorClass::Request;
        define TEMPLATE_PATH_INVALID_CODE = "BEADS_TEMPLATE_PATH_INVALID";
        Self::TemplatePathInvalid { .. } => None, BeadErrorClass::Request;
        define OUTPUT_PATH_INVALID_CODE = "BEADS_OUTPUT_PATH_INVALID";
        Self::OutputPathInvalid { .. } => None, BeadErrorClass::Request;
        alias OUTPUT_PATH_INVALID_CODE = "BEADS_OUTPUT_PATH_INVALID";
        Self::GraphPlanPathInvalid { .. } => Some(BeadStage::Repour), BeadErrorClass::Execution;
        define TEMPLATE_OUTSIDE_WORKING_DIR_CODE = "BEADS_TEMPLATE_OUTSIDE_WORKING_DIR";
        Self::TemplateOutsideWorkingDirectory { .. } => None, BeadErrorClass::Request;
        define OUTPUT_OUTSIDE_WORKING_DIR_CODE = "BEADS_OUTPUT_OUTSIDE_WORKING_DIR";
        Self::OutputOutsideWorkingDirectory { .. } => None, BeadErrorClass::Request;
        define OUTPUT_PATH_SYMLINK_CODE = "BEADS_OUTPUT_PATH_SYMLINK";
        Self::OutputPathSymlink { .. } => None, BeadErrorClass::Request;
        define PATH_NOT_UTF8_CODE = "BEADS_PATH_NOT_UTF8";
        Self::PathNotUtf8 { .. } => None, BeadErrorClass::Request;
        define VARIABLE_KEY_INVALID_CODE = "BEADS_VARIABLE_KEY_INVALID";
        Self::BeadVariableKeyInvalid { .. } => None, BeadErrorClass::Request;
        define VARIABLE_KEY_DUPLICATE_CODE = "BEADS_VARIABLE_KEY_DUPLICATE";
        Self::BeadVariableKeyDuplicate { .. } => None, BeadErrorClass::Request;
        define VARIABLE_VALUE_INVALID_CODE = "BEADS_VARIABLE_VALUE_INVALID";
        Self::BeadVariableValueInvalid { .. } => None, BeadErrorClass::Request;
        define FORMULA_NAME_REQUIRED_CODE = "BEADS_FORMULA_NAME_REQUIRED";
        Self::FormulaNameRequired => None, BeadErrorClass::Request;
        define POUR_AUTH_REQUIRED_CODE = "BEADS_POUR_AUTH_REQUIRED";
        Self::PourAuthorizationRequired => None, BeadErrorClass::Request;
        define POUR_AUTH_INVALID_CODE = "BEADS_POUR_AUTH_INVALID";
        Self::PourAuthorizationInvalid => None, BeadErrorClass::Request;
        define BD_UNAVAILABLE_CODE = "BEADS_BD_UNAVAILABLE";
        Self::BdUnavailable { .. } => Some(BeadStage::Validate), BeadErrorClass::Execution;
        define PROCESS_ARGUMENT_INVALID_CODE = "BEADS_PROCESS_ARGUMENT_INVALID";
        Self::ProcessArgumentInvalid { .. } => Some(BeadStage::Validate), BeadErrorClass::Execution;
        define PROCESS_OUTPUT_LIMIT_CODE = "BEADS_PROCESS_OUTPUT_LIMIT";
        Self::ProcessOutputLimitExceeded { stage, .. } => Some(*stage), BeadErrorClass::Execution;
        define RENDER_FAILED_CODE = "BEADS_RENDER_FAILED";
        Self::RenderFailed { .. } => Some(BeadStage::Render), BeadErrorClass::Execution;
        define COOK_FAILED_CODE = "BEADS_COOK_FAILED";
        Self::CookFailed { .. } => Some(BeadStage::Validate), BeadErrorClass::Execution;
        define WHERE_FAILED_CODE = "BEADS_WHERE_FAILED";
        Self::ActiveRegistryResolutionFailed { .. } => Some(BeadStage::ResolveActiveRegistry), BeadErrorClass::Execution;
        define FORMULA_OUTSIDE_ACTIVE_REGISTRY_CODE = "BEADS_FORMULA_OUTSIDE_ACTIVE_REGISTRY";
        Self::FormulaOutsideActiveRegistry { .. } => Some(BeadStage::ResolveActiveRegistry), BeadErrorClass::Execution;
        define FORMULA_REGISTRY_AMBIGUOUS_CODE = "BEADS_FORMULA_REGISTRY_AMBIGUOUS";
        Self::FormulaRegistryAmbiguous { .. } => Some(BeadStage::ResolveActiveRegistry), BeadErrorClass::Execution;
        define PREVIEW_POUR_FAILED_CODE = "BEADS_PREVIEW_POUR_FAILED";
        Self::PreviewPourFailed { .. } => Some(BeadStage::PreviewPour), BeadErrorClass::Execution;
        define POUR_FAILED_CODE = "BEADS_POUR_FAILED";
        Self::PourFailed { .. } => Some(BeadStage::Pour), BeadErrorClass::Execution;
        define GRAPH_DIRTY_CODE = "BEADS_GRAPH_DIRTY";
        Self::GraphDirty => Some(BeadStage::Repour), BeadErrorClass::Execution;
        define GRAPH_DIRTY_UNKNOWN_CODE = "BEADS_GRAPH_DIRTY_UNKNOWN";
        Self::GraphDirtyUnknown { .. } => Some(BeadStage::Repour), BeadErrorClass::Execution;
        define GRAPH_APPLY_PARTIAL_CODE = "BEADS_GRAPH_APPLY_PARTIAL";
        Self::GraphApplyPartial { .. } => Some(BeadStage::Repour), BeadErrorClass::Execution;
    }
}

impl BeadComposeError {
    /// Stable code an adapter reports when receipt deserialization fails.
    pub const RECEIPT_DESERIALIZATION_FAILED_CODE: &'static str =
        "BEADS_RECEIPT_DESERIALIZATION_FAILED";
    /// Stable code an adapter reports when output serialization fails.
    pub const OUTPUT_SERIALIZATION_FAILED_CODE: &'static str = "BEADS_OUTPUT_SERIALIZATION_FAILED";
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
    (reference)
    /// Closed wire vocabulary for `GraphRelationInvalidReason` (ADR-0023).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[non_exhaustive]
    pub enum GraphRelationInvalidReason {
        /// The `unknown_step` refusal reason.
        UnknownStep => "unknown_step",
        /// The `self_edge` refusal reason.
        SelfEdge => "self_edge",
        /// The `no_step` refusal reason.
        NoStep => "no_step",
        /// The `duplicate` refusal reason.
        Duplicate => "duplicate",
        /// The `parent_pair` refusal reason.
        ParentPair => "parent_pair",
        /// The `bead_not_found` refusal reason.
        BeadNotFound => "bead_not_found",
        /// The `registry_pour` refusal reason.
        RegistryPour => "registry_pour",
    }
}

impl std::fmt::Display for GraphRelationInvalidReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

wire_enum! {
    (reference)
    /// Closed wire vocabulary for `GraphFormulaUnsupportedReason` (ADR-0023).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[non_exhaustive]
    pub enum GraphFormulaUnsupportedReason {
        /// The `not_utf8` refusal reason.
        NotUtf8 => "not_utf8",
        /// The `vars_declared` refusal reason.
        VarsDeclared => "vars_declared",
        /// The `bead_variables_set` refusal reason.
        BeadVariablesSet => "bead_variables_set",
        /// The `composition` refusal reason.
        Composition => "composition",
        /// The `unknown_key` refusal reason.
        UnknownKey => "unknown_key",
        /// The `step_construct` refusal reason.
        StepConstruct => "step_construct",
        /// The `reserved_metadata` refusal reason.
        ReservedMetadata => "reserved_metadata",
        /// The `label_comma` refusal reason.
        LabelComma => "label_comma",
        /// The `step_graph` refusal reason.
        StepGraph => "step_graph",
    }
}

impl std::fmt::Display for GraphFormulaUnsupportedReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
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

fn missing_edge_commands(edges: &[MissingEdge]) -> String {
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
        .collect::<Vec<_>>()
        .join("; ")
}

impl GraphIdField {
    /// Return the grammar rule an identifier of this field must satisfy.
    #[must_use]
    pub fn rule(self) -> &'static str {
        graph_id_rule(self)
    }
}

#[cfg(test)]
mod tests {
    use super::BeadComposeError;

    #[test]
    fn partial_recovery_matches_whether_the_outcome_is_uncertain() {
        for outcome_uncertain in [false, true] {
            let error = BeadComposeError::GraphApplyPartial {
                details: Box::new(crate::revision::GraphApplyPartial {
                    applied: vec![],
                    pending: vec![],
                    outcome_uncertain,
                    cause_code: "BD_FAILED".into(),
                    failed_operation: "update".into(),
                    cause: "failed".into(),
                }),
            };
            assert_eq!(error.stage(), Some(crate::BeadStage::Repour));
            let value = serde_json::to_value(&error).expect("error serializes");
            let recovery = value["recovery"].as_str().expect("recovery text");
            assert_eq!(
                recovery.contains("uncertain operation"),
                outcome_uncertain,
                "{recovery}"
            );
            assert!(recovery.contains("rerun repour"), "{recovery}");
        }
    }
}
