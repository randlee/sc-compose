//! Versioned public contract types for Beads composition.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::error::{BeadComposeError, GraphIdField};

macro_rules! wire_enum {
    (
        ($receiver:ident)
        $(#[$meta:meta])*
        $visibility:vis enum $name:ident {
            $( $(#[$variant_meta:meta])* $variant:ident $( { $(#[$field_meta:meta])* $field:ident : $field_type:ty } )? => $wire:literal, )+
        }
    ) => {
        $(#[$meta])*
        $visibility enum $name {
            $(
                $(#[$variant_meta])*
                #[serde(rename = $wire)]
                $variant $( { $(#[$field_meta])* $field: $field_type } )?,
            )+
        }

        impl $name {
            /// All stable wire names in declaration order.
            pub const ALL: &[&'static str] = &[$($wire,)+];
        }

        wire_enum!(@method $receiver $name; $( $variant $( { $(#[$field_meta])* $field: $field_type } )? => $wire, )+);
    };
    (@method value $name:ident; $( $variant:ident $( { $(#[$field_meta:meta])* $field:ident : $field_type:ty } )? => $wire:literal, )+) => {
        impl $name {
            /// Return the variant's stable wire name.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(wire_enum!(@match_pattern $variant $(, $field)? ) => $wire,)+
                }
            }
        }
    };
    (@method reference $name:ident; $( $variant:ident $( { $(#[$field_meta:meta])* $field:ident : $field_type:ty } )? => $wire:literal, )+) => {
        impl $name {
            /// Return the variant's stable wire name.
            #[must_use]
            pub const fn as_str(&self) -> &'static str {
                match self {
                    $(wire_enum!(@match_pattern $variant $(, $field)? ) => $wire,)+
                }
            }
        }
    };
    (@match_pattern $variant:ident) => {
        Self::$variant
    };
    (@match_pattern $variant:ident, $field:ident) => {
        Self::$variant { .. }
    };
}

pub(crate) use wire_enum;

/// Stable schema identifier for the Beads composition protocol.
pub const BEADS_SCHEMA_V1: &str = "sc-compose/beads/v1";

/// Selects which program evaluates ordinary Beads variable expressions.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BeadRenderBy {
    /// Evaluate the full template in sc-compose before invoking bd.
    #[default]
    ScCompose,
    /// Preserve the v1.7.0 bd-owned substitution path.
    Bd,
}

/// Additive execution options; the request wire layout remains unchanged.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BeadExecutionOptions {
    /// Owner of ordinary formula expression rendering.
    pub render_by: BeadRenderBy,
    /// Enable schema-scoped undeclared-variable validation.
    pub strict: bool,
}

wire_enum! {
    (value)
    /// Requested Beads composition operation.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
    #[non_exhaustive]
    pub enum BeadOperation {
        /// Render a template without invoking Beads.
        Render => "render",
        /// Render and validate the formula with `bd cook --dry-run`.
        Validate => "validate",
        /// Render, validate, and preview `bd mol pour --dry-run`.
        PreviewPour => "preview_pour",
        /// Render, validate, and create persistent Beads state when authorized.
        Pour => "pour",
        /// Preview graph children under an existing parent.
        PreviewAttach => "preview_attach",
        /// Atomically attach graph children under an existing parent.
        Attach => "attach",
        /// Converge the beads of an earlier graph pour onto the updated plan.
        /// The request's `parent` names the pour root; `ref` must be absent.
        Repour => "repour",
        /// Preview the changes of a graph revision without writing beads.
        PreviewRepour => "preview_repour",
    }
}

impl BeadOperation {
    pub(crate) const fn is_attach(self) -> bool {
        matches!(self, Self::Attach | Self::PreviewAttach)
    }

    pub(crate) const fn is_pour(self) -> bool {
        matches!(self, Self::Pour | Self::PreviewPour)
    }

    pub(crate) const fn writes_beads(self) -> bool {
        matches!(self, Self::Attach | Self::Pour | Self::Repour)
    }

    pub(crate) const fn is_repour(self) -> bool {
        matches!(self, Self::Repour | Self::PreviewRepour)
    }
}

wire_enum! {
    (value)
    /// Explicit authorization required for a persistent pour.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
    pub enum PourAuthorization {
        /// Permit exactly one persistent Beads creation operation.
        CreatePersistentBeads => "CreatePersistentBeads",
    }
}

impl TryFrom<&str> for PourAuthorization {
    type Error = BeadComposeError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let authorization = Self::CreatePersistentBeads;
        if value == authorization.as_str() {
            Ok(authorization)
        } else {
            Err(BeadComposeError::PourAuthorizationInvalid)
        }
    }
}

impl<'de> Deserialize<'de> for PourAuthorization {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        value
            .as_str()
            .and_then(|value| Self::try_from(value).ok())
            .ok_or_else(|| D::Error::custom(BeadComposeError::PourAuthorizationInvalid))
    }
}

/// Request for one host-neutral Beads composition operation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeadComposeRequest {
    /// Must equal [`BEADS_SCHEMA_V1`].
    pub schema: String,
    /// Requested operation.
    pub operation: BeadOperation,
    /// Root that confines template and ordinary output paths.
    pub working_directory: PathBuf,
    /// Additional roots allowed for reading templates and includes.
    #[serde(default)]
    pub allowed_roots: Vec<PathBuf>,
    /// Input `.formula.toml.j2` or `.formula.json.j2` template path.
    pub template: PathBuf,
    /// Explicit destination `.formula.toml` or `.formula.json` path.
    pub rendered_formula: PathBuf,
    /// Structured values supplied to fixed triple-brace composition expressions.
    pub compose_variables: Map<String, Value>,
    /// Required active-registry formula name for preview and persistent pour.
    pub formula_name: Option<FormulaName>,
    /// Sorted scalar variables supplied to Beads as `--var key=value`.
    #[serde(deserialize_with = "deserialize_unique_bead_variables")]
    pub bead_variables: BTreeMap<String, String>,
    /// Optional direct path to the `bd` executable; defaults to `bd`.
    pub bd_executable: Option<PathBuf>,
    /// Required sentinel for [`BeadOperation::Pour`].
    pub pour_authorization: Option<PourAuthorization>,
    /// Existing parent for an attach operation.
    #[serde(default)]
    pub parent: Option<BeadId>,
    /// Attachment identity within the parent.
    #[serde(default, rename = "ref")]
    pub ref_: Option<GraphRef>,
    /// Additional dependencies between steps and existing beads.
    #[serde(default)]
    pub relations: Vec<BeadRelation>,
}

fn deserialize_unique_bead_variables<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<String, String>, D::Error>
where
    D: Deserializer<'de>,
{
    let parsed = crate::request::BeadVariables::deserialize(deserializer)?;
    match parsed.duplicate {
        Some(key) => Err(D::Error::custom(
            BeadComposeError::BeadVariableKeyDuplicate { key },
        )),
        None => Ok(parsed.values),
    }
}

/// Parse a JSON request into the stable Beads composition contract.
///
/// This boundary preserves duplicate runtime-variable keys as
/// [`BeadComposeError::BeadVariableKeyDuplicate`] instead of exposing a
/// serializer-specific error to adapters. Invalid authorization sentinels return
/// [`BeadComposeError::PourAuthorizationInvalid`]; unrecognized relation endpoint
/// prefixes return [`BeadComposeError::RelationEndpointInvalid`].
///
/// # Errors
///
/// Returns a stable [`BeadComposeError`] when the input is malformed or does
/// not deserialize into the v1 request contract.
pub fn parse_request(input: &str) -> Result<BeadComposeRequest, BeadComposeError> {
    crate::request::parse_request(input)
}

/// Parse a request, retaining attach identifier refusals as receipts.
///
/// # Errors
/// Request-shape and authorization errors retain [`parse_request`]'s errors.
pub fn parse_request_with_outcome(input: &str) -> Result<RequestParseOutcome, BeadComposeError> {
    crate::request::parse_request_with_outcome(input, None)
}

/// Parse a request whose operation is decided by the caller, not the file.
///
/// Every operation-dependent check (authorization precedence, reference
/// grammar, identifier error class) uses `operation`; the returned request
/// carries it. Duplicate-field and source-location handling are unchanged.
///
/// # Errors
/// Request-shape and authorization errors retain [`parse_request`]'s errors.
pub fn parse_request_for_operation(
    input: &str,
    operation: BeadOperation,
) -> Result<RequestParseOutcome, BeadComposeError> {
    crate::request::parse_request_with_outcome(input, Some(operation))
}

/// A valid request or an attach identifier validation refusal.
#[derive(Clone, Debug, PartialEq)]
pub enum RequestParseOutcome {
    /// Fully typed request ready for execution.
    Ready(BeadComposeRequest),
    /// Refused request with its canonical identifier diagnostic.
    Refused(RefusedBeadComposeReceipt),
}

/// Canonical owned diagnostic retained alongside a refused receipt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeadDiagnostic {
    /// Stable protocol error code.
    pub code: String,
    /// Native error message including the applicable rule.
    pub message: String,
    /// Typed wire details, including field, original value, and rule for ids.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
    /// Actionable recovery guidance from the core error contract.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery: Option<String>,
}

/// Existing receipt fields plus an additive canonical refusal diagnostic.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RefusedBeadComposeReceipt {
    /// Ordinary receipt readable by existing receipt consumers.
    #[serde(flatten)]
    pub receipt: BeadComposeReceipt,
    /// Diagnostic for the invalid identifier that caused this refusal.
    pub error: BeadDiagnostic,
}

/// Parse relation JSON using the same stable endpoint errors as requests.
///
/// # Errors
///
/// Returns [`BeadComposeError::RelationEndpointInvalid`] for an unrecognized
/// endpoint prefix, or a request-deserialization error for other malformed data.
pub fn parse_relations(value: Value) -> Result<Vec<BeadRelation>, BeadComposeError> {
    crate::request::parse_relations(value)
}

/// Completed host-neutral Beads composition operation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeadComposeReceipt {
    /// Always [`BEADS_SCHEMA_V1`].
    pub schema: String,
    /// Requested operation.
    pub operation: BeadOperation,
    /// Normalized absolute rendered formula path.
    pub rendered_formula: PathBuf,
    /// Attempted stage evidence in execution order.
    pub stages: Vec<BeadStageReceipt>,
    /// Final operation result.
    pub outcome: BeadOutcome,
    /// Selected pour mode, absent for operations without a pour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pour_mode: Option<BeadPourMode>,
    /// Graph plan and resulting identities, when using graph construction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<BeadGraph>,
    /// Edges to repair after a `GraphEdgeMissing` refusal, independent of stage output.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_edges: Vec<MissingEdge>,
}

wire_enum! {
    (value)
    /// One discrete execution stage.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
    #[non_exhaustive]
    pub enum BeadStage {
        /// Template rendering.
        Render => "render",
        /// `bd cook --dry-run` validation.
        Validate => "validate",
        /// `bd where --json` active-registry resolution.
        ResolveActiveRegistry => "resolve_active_registry",
        /// `bd mol pour --dry-run` preview.
        PreviewPour => "preview_pour",
        /// Authorized persistent `bd mol pour`.
        Pour => "pour",
        /// Preview graph children under an existing parent.
        PreviewAttach => "preview_attach",
        /// Atomically attach graph children under an existing parent.
        Attach => "attach",
        /// Converge an earlier graph pour onto its updated plan.
        Repour => "repour",
    }
}

wire_enum! {
    (reference)
    /// Outcome of a stage.
    #[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
    pub enum BeadStageOutcome {
        /// Stage completed successfully.
        Succeeded => "succeeded",
        /// Stage was intentionally not needed for the requested operation.
        Skipped => "skipped",
        /// Stage failed with a stable error code.
        Failed {
            /// Stable `BEADS_*` error code.
            code: String
        } => "failed",
    }
}

/// Bounded diagnostic evidence for an attempted stage.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BeadStageReceipt {
    /// Stage represented by this evidence.
    pub stage: BeadStage,
    /// Executable and arguments passed directly to the process runner.
    pub argv: Vec<String>,
    /// Exit status when a process ran.
    pub exit_status: Option<i32>,
    /// Wall-clock duration rounded down to milliseconds.
    pub elapsed_ms: u64,
    /// Bounded standard-output evidence.
    pub stdout_excerpt: String,
    /// Bounded standard-error excerpt or diagnostic text for a failed stage.
    pub stderr_excerpt: String,
    /// Final stage classification.
    pub outcome: BeadStageOutcome,
}

impl BeadStageReceipt {
    pub(crate) fn no_process(
        stage: BeadStage,
        stderr_excerpt: String,
        outcome: BeadStageOutcome,
    ) -> Self {
        Self {
            stage,
            argv: Vec::new(),
            exit_status: None,
            elapsed_ms: 0,
            stdout_excerpt: String::new(),
            stderr_excerpt,
            outcome,
        }
    }
}

wire_enum! {
    (reference)
    /// Final operation outcome.
    #[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
    #[non_exhaustive]
    pub enum BeadOutcome {
        /// All requested stages succeeded.
        Succeeded => "succeeded",
        /// A safe precondition refused the operation.
        Refused {
            /// Stable `BEADS_*` error code.
            code: String
        } => "refused",
        /// A rendering or external-process stage failed.
        Failed {
            /// Stable `BEADS_*` error code.
            code: String
        } => "failed",
    }
}

/// Metadata key identifying graphs constructed by sc-compose (ADR-0023).
pub const PROVENANCE_KEY: &str = "sc_compose_graph";

// The macro keeps validation identical at the Rust and serde boundaries.
macro_rules! graph_string {
    ($name:ident, $field:path, $rule:literal, $valid:expr) => {
        #[doc = $rule]
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Validate a value according to the ADR-0023 identifier rule.
            ///
            /// # Errors
            /// Returns `GraphIdInvalid` when the value violates this type's rule.
            pub fn new(value: impl Into<String>) -> Result<Self, BeadComposeError> {
                let value = value.into();
                if ($valid)(&value) {
                    Ok(Self(value))
                } else {
                    Err(BeadComposeError::GraphIdInvalid {
                        field: $field,
                        value,
                    })
                }
            }

            /// Borrow the validated string.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl TryFrom<String> for $name {
            type Error = BeadComposeError;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

graph_string!(
    FormulaName,
    GraphIdField::Formula,
    "A portable formula name: ASCII letters, digits, underscores, dots and hyphens; no leading dot/hyphen or consecutive dots.",
    |s: &str| s
        .as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        && !s.contains("..")
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
);

impl FormulaName {
    /// Preserve a Phase R registry formula name that predates graph validation.
    pub(crate) fn legacy(value: String) -> Self {
        Self(value)
    }

    /// Resolve a request's `formula_name` under the operation-aware
    /// compatibility boundary shared by the JSON parser and foreign adapters.
    ///
    /// Attach operations require the portable grammar. Every other operation
    /// keeps the Phase R behaviour: a name outside the grammar is preserved
    /// as-is (ADR-0023 Decision 1), and an empty name means no formula name.
    ///
    /// # Errors
    ///
    /// Returns [`BeadComposeError::GraphIdInvalid`] for a name outside the
    /// portable grammar on an attach operation.
    pub fn for_operation(
        operation: BeadOperation,
        value: String,
    ) -> Result<Option<Self>, BeadComposeError> {
        match Self::new(value.clone()) {
            Ok(name) => Ok(Some(name)),
            Err(_) if !operation.is_attach() => {
                Ok((!value.is_empty()).then(|| Self::legacy(value)))
            }
            Err(error) => Err(error),
        }
    }
}

graph_string!(
    BeadId,
    GraphIdField::Bead,
    "A non-empty bead id containing no whitespace.",
    |s: &str| !s.is_empty()
        && !s
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
);
graph_string!(
    GraphRef,
    GraphIdField::Ref,
    "An attachment reference matching `[A-Za-z0-9_-]{1,32}`.",
    |s: &str| (1..=32).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
);
graph_string!(
    StepId,
    GraphIdField::Step,
    "A step id matching `[A-Za-z0-9_]{1,64}`; hyphens are forbidden.",
    |s: &str| (1..=64).contains(&s.len())
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
);
graph_string!(
    Sha256Digest,
    GraphIdField::Digest,
    "A `sha256:` prefix followed by exactly 64 lowercase hexadecimal digits.",
    |s: &str| s.strip_prefix("sha256:").is_some_and(|hex| hex.len() == 64
        && hex
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
);

wire_enum! {
    (value)
    /// How a formula is poured.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[non_exhaustive]
    pub enum BeadPourMode {
        /// Existing registry-based pour.
        Registry => "registry",
        /// Atomic graph construction.
        Graph => "graph",
    }
}

/// Graph construction mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum BeadGraphMode {
    /// Create a new molecule root.
    Pour,
    /// Attach children under an existing parent.
    Attach,
}

wire_enum! {
    (value)
    /// Well-known bd dependency types, excluding hierarchy-owned parent-child.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[non_exhaustive]
    pub enum BeadDependencyType {
        /// The `Blocks` dependency type.
        Blocks => "blocks",
        /// The `ConditionalBlocks` dependency type.
        ConditionalBlocks => "conditional-blocks",
        /// The `WaitsFor` dependency type.
        WaitsFor => "waits-for",
        /// The `Related` dependency type.
        Related => "related",
        /// The `DiscoveredFrom` dependency type.
        DiscoveredFrom => "discovered-from",
        /// The `RepliesTo` dependency type.
        RepliesTo => "replies-to",
        /// The `RelatesTo` dependency type.
        RelatesTo => "relates-to",
        /// The `Duplicates` dependency type.
        Duplicates => "duplicates",
        /// The `Supersedes` dependency type.
        Supersedes => "supersedes",
        /// The `AuthoredBy` dependency type.
        AuthoredBy => "authored-by",
        /// The `AssignedTo` dependency type.
        AssignedTo => "assigned-to",
        /// The `ApprovedBy` dependency type.
        ApprovedBy => "approved-by",
        /// The `Attests` dependency type.
        Attests => "attests",
        /// The `Tracks` dependency type.
        Tracks => "tracks",
        /// The `Until` dependency type.
        Until => "until",
        /// The `CausedBy` dependency type.
        CausedBy => "caused-by",
        /// The `Validates` dependency type.
        Validates => "validates",
        /// The `DelegatedFrom` dependency type.
        DelegatedFrom => "delegated-from",
    }
}

/// A step or existing bead endpoint, encoded as `step:<id>` or `bead:<id>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(try_from = "String", into = "String")]
pub enum BeadEndpoint {
    /// A step of the rendered formula.
    Step(StepId),
    /// A bead that already exists.
    Bead(BeadId),
}

impl TryFrom<String> for BeadEndpoint {
    type Error = BeadComposeError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if let Some(id) = value.strip_prefix("step:") {
            return StepId::new(id).map(Self::Step);
        }
        if let Some(id) = value.strip_prefix("bead:") {
            return BeadId::new(id).map(Self::Bead);
        }
        Err(BeadComposeError::RelationEndpointInvalid { value })
    }
}

impl From<BeadEndpoint> for String {
    fn from(endpoint: BeadEndpoint) -> Self {
        match endpoint {
            BeadEndpoint::Bead(id) => encode_endpoint("bead:", id.as_str()),
            BeadEndpoint::Step(id) => encode_endpoint("step:", id.as_str()),
        }
    }
}

impl std::fmt::Display for BeadEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bead(id) => write_endpoint(f, "bead:", id.as_ref()),
            Self::Step(id) => write_endpoint(f, "step:", id.as_ref()),
        }
    }
}

/// A directed relation requested in addition to formula dependencies.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeadRelation {
    /// Dependent endpoint.
    pub from: BeadEndpoint,
    /// Dependency endpoint.
    pub to: BeadEndpoint,
    /// Dependency type.
    #[serde(rename = "type")]
    pub kind: BeadDependencyType,
}

/// The planned or applied graph and its resolved bead identities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BeadGraph {
    /// Construction mode.
    pub mode: BeadGraphMode,
    /// Attach parent, or created pour root.
    pub parent: Option<BeadId>,
    /// Attachment reference, absent for pour.
    #[serde(rename = "ref")]
    pub ref_: Option<GraphRef>,
    /// Formula name.
    pub formula: FormulaName,
    /// Hash of normalized rendered formula text.
    pub revision: Sha256Digest,
    /// Graph plan path, absent when nothing must be created.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_path: Option<PathBuf>,
    /// Step-to-bead mapping; empty for pour preview.
    pub ids: BTreeMap<StepId, BeadId>,
    /// Nodes in plan order.
    pub nodes: Vec<BeadGraphNode>,
    /// Edges in plan order.
    pub edges: Vec<BeadGraphEdge>,
    /// Detailed changes planned or applied during graph revision.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<crate::revision::GraphChange>,
}

/// One planned or applied graph node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeadGraphNode {
    /// Formula step, or None for the pour root.
    pub step: Option<StepId>,
    /// Known bead id, absent until bd assigns one.
    pub id: Option<BeadId>,
    /// Node action.
    pub action: BeadNodeAction,
}

/// A graph receipt endpoint, encoded as a bead id, `step:<id>`, or `_root`.
///
/// The wire format reserves `step:` and `_root` for unresolved identities.
/// Construct `Bead` explicitly for an existing bead with either spelling.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(try_from = "String", into = "String")]
pub enum GraphEndpoint {
    /// A resolved bead id.
    Bead(BeadId),
    /// A step whose bead id has not yet been assigned.
    Step(StepId),
    /// The unassigned pour root.
    Root,
}

impl TryFrom<String> for GraphEndpoint {
    type Error = BeadComposeError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value == "_root" {
            Ok(Self::Root)
        } else if let Some(step) = value.strip_prefix("step:") {
            StepId::new(step).map(Self::Step)
        } else {
            BeadId::new(value).map(Self::Bead)
        }
    }
}

impl GraphEndpoint {
    pub(crate) fn encoded(&self) -> String {
        match self {
            Self::Bead(id) => encode_endpoint("", id.as_str()),
            Self::Step(id) => encode_endpoint("step:", id.as_str()),
            Self::Root => "_root".to_owned(),
        }
    }
}

fn encode_endpoint(prefix: &str, id: &str) -> String {
    let mut encoded = String::new();
    write_endpoint(&mut encoded, prefix, id).expect("writing to a String cannot fail");
    encoded
}

fn write_endpoint(output: &mut impl std::fmt::Write, prefix: &str, id: &str) -> std::fmt::Result {
    output.write_str(prefix)?;
    output.write_str(id)
}

impl std::fmt::Display for GraphEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.encoded())
    }
}

impl From<GraphEndpoint> for String {
    fn from(value: GraphEndpoint) -> Self {
        value.to_string()
    }
}

graph_string!(
    DependencyName,
    GraphIdField::DependencyType,
    "A custom dependency token: an ASCII letter followed by ASCII letters, digits, underscores or hyphens.",
    |s: &str| s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
);

/// A validated graph dependency kind, including hierarchy and custom bd types.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(try_from = "String", into = "String")]
pub enum GraphDependencyType {
    /// A well-known user relation kind.
    Known(BeadDependencyType),
    /// A generated hierarchy edge, unavailable in request relations.
    ParentChild,
    /// A validated custom type observed in existing bd state.
    Other(DependencyName),
}

impl TryFrom<String> for GraphDependencyType {
    type Error = BeadComposeError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value == "parent-child" {
            return Ok(Self::ParentChild);
        }
        if let Ok(kind) =
            serde_json::from_value::<BeadDependencyType>(serde_json::Value::String(value.clone()))
        {
            return Ok(Self::Known(kind));
        }
        DependencyName::new(value).map(Self::Other)
    }
}

impl From<BeadDependencyType> for GraphDependencyType {
    fn from(kind: BeadDependencyType) -> Self {
        Self::Known(kind)
    }
}

impl std::fmt::Display for GraphDependencyType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Known(kind) => f.write_str(kind.as_str()),
            Self::ParentChild => f.write_str("parent-child"),
            Self::Other(name) => name.fmt(f),
        }
    }
}

impl From<GraphDependencyType> for String {
    fn from(value: GraphDependencyType) -> Self {
        value.to_string()
    }
}

/// One planned or applied graph edge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeadGraphEdge {
    /// Dependent bead id or unresolved step:<id>.
    pub from: GraphEndpoint,
    /// Dependency bead id or unresolved step:<id>.
    pub to: GraphEndpoint,
    /// Dependency type, including generated parent-child edges.
    #[serde(rename = "type")]
    pub kind: GraphDependencyType,
    /// Edge action.
    pub action: BeadEdgeAction,
}

/// Outcome for a graph node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum BeadNodeAction {
    /// Will be created.
    Create,
    /// Was created.
    Created,
    /// Already exists and remains untouched.
    Existing,
    /// Already exists and its plan-owned fields will be updated.
    Update,
    /// Already existed and its plan-owned fields were updated.
    Updated,
    /// Exists but is no longer in the plan; it is left in place, not deleted.
    Retained,
}

/// Outcome for a graph edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum BeadEdgeAction {
    /// Will be added.
    Add,
    /// Was added.
    Added,
    /// Already exists and remains untouched.
    Existing,
    /// Exists but is no longer in the plan; it is left in place, not deleted.
    Retained,
}

/// An absent dependency between existing beads requiring manual repair.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingEdge {
    /// Dependent bead id.
    pub from: BeadId,
    /// Dependency bead id.
    pub to: BeadId,
    /// Required dependency type.
    #[serde(rename = "type")]
    pub kind: GraphDependencyType,
}

/// Identity metadata carried by every bead the graph engine creates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeadGraphProvenance {
    /// Provenance format version; always 1.
    pub v: u32,
    /// Construction mode.
    pub mode: BeadGraphMode,
    /// Formula name.
    pub formula: FormulaName,
    /// Normalized rendered formula hash.
    pub revision: Sha256Digest,
    /// Hash of canonical mode and sorted relations.
    pub inputs: Sha256Digest,
    /// Attach parent, absent on pour.
    pub parent: Option<BeadId>,
    /// Attachment reference, absent on pour.
    #[serde(rename = "ref")]
    pub ref_: Option<GraphRef>,
    /// Formula step, absent on a pour root.
    pub step: Option<StepId>,
}

#[cfg(test)]
mod operation_tests {
    use super::BeadOperation;

    #[test]
    fn operation_families_preserve_preview_and_write_boundaries() {
        use BeadOperation::{
            Attach, Pour, PreviewAttach, PreviewPour, PreviewRepour, Render, Repour, Validate,
        };
        for (operation, attach, pour, repour, writes) in [
            (Render, false, false, false, false),
            (Validate, false, false, false, false),
            (PreviewPour, false, true, false, false),
            (Pour, false, true, false, true),
            (PreviewAttach, true, false, false, false),
            (Attach, true, false, false, true),
            (Repour, false, false, true, true),
            (PreviewRepour, false, false, true, false),
        ] {
            assert_eq!(operation.is_attach(), attach, "{operation:?}");
            assert_eq!(operation.is_pour(), pour, "{operation:?}");
            assert_eq!(operation.is_repour(), repour, "{operation:?}");
            assert_eq!(operation.writes_beads(), writes, "{operation:?}");
        }
    }
}
