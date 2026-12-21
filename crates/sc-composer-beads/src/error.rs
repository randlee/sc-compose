//! Stable Beads composition failures.
//!
//! Every failure is a [`sc_error::Error`] built from a row of [`crate::codes`].
//! Conditions that carry structured context are built by the free functions
//! below, which attach the `details` JSON and the typed payloads that
//! [`crate::BeadDiagnostic`] and the CLI read.

#[cfg(test)]
mod code_table_tests;
#[cfg(test)]
mod messages_tests;
mod presentation;

pub use crate::revision::GraphConflictReason;
pub use presentation::shell_quote;
pub use sc_composer::escape_human_text;

use std::error::Error as StdError;
use std::path::{Path, PathBuf};

use sc_error::{Code, Detail, Error, Field, Finite};
use serde::Serialize;
use serde_json::{Value, json};

use crate::codes;
use crate::contract::{BeadId, BeadStage, GraphDependencyType, MissingEdge};
use crate::revision::{GraphApplyPartial, GraphChange, change_summary};

/// The one error value this crate returns.
pub type BeadComposeError = Error;

sc_composer::wire_enum! {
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

sc_composer::wire_enum! {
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

sc_composer::wire_enum! {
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

sc_composer::wire_enum! {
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

pub(crate) mod messages;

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

/// Stage of each row that belongs to one; a process output limit carries its own.
const ROW_STAGES: &[(Code, BeadStage)] = &[
    (codes::BEADS_GRAPH_PLAN_PATH_INVALID, BeadStage::Repour),
    (codes::BEADS_BD_UNAVAILABLE, BeadStage::Validate),
    (codes::BEADS_BD_CAPTURE_FAILED, BeadStage::Validate),
    (codes::BEADS_PROCESS_ARGUMENT_INVALID, BeadStage::Validate),
    (codes::BEADS_RENDER_FAILED, BeadStage::Render),
    (codes::BEADS_COOK_FAILED, BeadStage::Validate),
    (codes::BEADS_WHERE_FAILED, BeadStage::ResolveActiveRegistry),
    (
        codes::BEADS_FORMULA_OUTSIDE_ACTIVE_REGISTRY,
        BeadStage::ResolveActiveRegistry,
    ),
    (
        codes::BEADS_FORMULA_REGISTRY_AMBIGUOUS,
        BeadStage::ResolveActiveRegistry,
    ),
    (codes::BEADS_PREVIEW_POUR_FAILED, BeadStage::PreviewPour),
    (codes::BEADS_POUR_FAILED, BeadStage::Pour),
    (codes::BEADS_GRAPH_ID_INVALID, BeadStage::Validate),
    (codes::BEADS_GRAPH_PLAN_CHANGED, BeadStage::Repour),
    (codes::BEADS_GRAPH_DIRTY, BeadStage::Repour),
    (codes::BEADS_GRAPH_DIRTY_UNKNOWN, BeadStage::Repour),
    (codes::BEADS_GRAPH_APPLY_PARTIAL, BeadStage::Repour),
];

/// The stage of a row of the code table, or `None` before any stage ran.
pub(crate) fn row_stage(code: Code) -> Option<BeadStage> {
    ROW_STAGES
        .iter()
        .find_map(|(row, stage)| (*row == code).then_some(*stage))
}

/// Return the stage this error belongs to, or `None` for a request error
/// found before any stage ran.
#[must_use]
pub fn error_stage(error: &Error) -> Option<BeadStage> {
    error
        .detail::<BeadStage>()
        .copied()
        .or_else(|| row_stage(error.code()))
}

/// Return the stable wire code of a Beads error.
#[must_use]
pub fn error_code(error: &Error) -> &'static str {
    error.code().wire()
}

/// Whether `error` carries one of `codes`.
pub(crate) fn is_code(error: &Error, set: &[Code]) -> bool {
    set.contains(&error.code())
}

/// Return recovery guidance from the same source used by text and JSON.
pub(crate) fn error_recovery(error: &Error) -> Option<String> {
    error.fields().hints.pop().filter(|hint| !hint.is_empty())
}

/// JSON `details` of an error that carries structured context.
#[derive(Clone, Debug)]
pub(crate) struct Details(pub(crate) Value);

/// Missing edges of a refused attach, in plan order.
#[derive(Clone, Debug)]
pub struct MissingEdges(pub Vec<MissingEdge>);

/// The bd command, exit status and cause of a failed or unconfirmed graph command.
#[derive(Clone, Debug, Serialize)]
pub struct GraphCommand {
    /// Attempted bd argv, or empty for local plan preflight.
    pub command: Vec<String>,
    /// Exit status, or `None` for local preflight or a signal.
    pub status: Option<i32>,
    /// Short diagnostic for the process, parse, or response-shape failure.
    pub cause: String,
}

/// The two beads and edge types of an `EdgeConflict`.
#[derive(Clone, Debug, Serialize)]
pub struct EdgeConflict {
    /// Dependent bead.
    pub from: BeadId,
    /// Dependency bead.
    pub to: BeadId,
    /// Existing edge type.
    pub existing: GraphDependencyType,
    /// Requested edge type.
    pub requested: GraphDependencyType,
}

/// The path and rule of a refused output or graph-plan path.
#[derive(Clone, Debug)]
pub struct PathRule {
    /// Refused path as presented to the caller.
    pub path: PathBuf,
    /// Why the path was refused; empty for a symbolic link.
    pub rule: String,
}

/// The rendering failure text without its row prefix.
#[derive(Clone, Debug)]
pub(crate) struct RenderMessage(pub(crate) String);

/// A staging cleanup failure that followed the primary failure.
#[derive(Debug)]
pub(crate) struct Cleanup {
    pub(crate) path: PathBuf,
    pub(crate) cleanup: std::io::Error,
}

fn object<const N: usize>(entries: [(&'static str, Field); N]) -> Field {
    Field::Object(
        entries
            .into_iter()
            .map(|(key, value)| (key.into(), value))
            .collect(),
    )
}

fn value_field(value: &Value) -> Field {
    match value {
        Value::Null => Field::Null,
        Value::Bool(value) => (*value).into(),
        Value::String(value) => value.clone().into(),
        Value::Number(value) => value
            .as_i64()
            .map(Field::Int)
            .or_else(|| value.as_u64().map(Field::UInt))
            .unwrap_or_else(|| {
                // serde_json::Number without arbitrary_precision only stores finite numbers.
                Field::Float(
                    value
                        .as_f64()
                        .and_then(Finite::new)
                        .expect("serde_json numbers are finite"),
                )
            }),
        Value::Array(values) => Field::List(values.iter().map(value_field).collect()),
        Value::Object(values) => Field::Object(
            values
                .iter()
                .map(|(key, value)| (key.clone().into(), value_field(value)))
                .collect(),
        ),
    }
}

impl Detail for Details {
    fn field(&self) -> (&'static str, Field) {
        ("details", value_field(&self.0))
    }
}

impl Detail for Cleanup {
    fn field(&self) -> (&'static str, Field) {
        (
            "cleanup",
            object([
                ("path", self.path.as_path().into()),
                ("cleanup", self.cleanup.to_string().into()),
            ]),
        )
    }
}

impl Detail for RenderMessage {
    fn field(&self) -> (&'static str, Field) {
        ("render_message", self.0.clone().into())
    }
}

impl Detail for PathRule {
    fn field(&self) -> (&'static str, Field) {
        (
            "path_rule",
            object([
                ("path", self.path.as_path().into()),
                ("rule", self.rule.clone().into()),
            ]),
        )
    }
}

macro_rules! text_detail {
    ($type:ty, $key:literal) => {
        impl Detail for $type {
            fn field(&self) -> (&'static str, Field) {
                ($key, self.to_string().into())
            }
        }
    };
}
text_detail!(BeadStage, "stage");
text_detail!(GraphIdField, "field");
text_detail!(GraphFormulaUnsupportedReason, "reason");
text_detail!(GraphRelationInvalidReason, "reason");
text_detail!(RelationRuleInvalidReason, "reason");
text_detail!(GraphConflictReason, "reason");

impl Detail for EdgeConflict {
    fn field(&self) -> (&'static str, Field) {
        (
            "conflict",
            object([
                ("from", self.from.as_str().into()),
                ("to", self.to.as_str().into()),
                ("existing", self.existing.to_string().into()),
                ("requested", self.requested.to_string().into()),
            ]),
        )
    }
}

impl Detail for MissingEdges {
    fn field(&self) -> (&'static str, Field) {
        (
            "missing_edges",
            Field::List(
                self.0
                    .iter()
                    .zip(missing_edge_commands(&self.0))
                    .map(|(edge, command)| {
                        object([
                            ("from", edge.from.as_str().into()),
                            ("to", edge.to.as_str().into()),
                            ("command", command.into()),
                        ])
                    })
                    .collect(),
            ),
        )
    }
}

impl Detail for GraphCommand {
    fn field(&self) -> (&'static str, Field) {
        (
            "graph_command",
            object([
                ("command", self.command.clone().into()),
                ("status", self.status.map(i64::from).into()),
                ("cause", self.cause.clone().into()),
            ]),
        )
    }
}

impl Detail for GraphApplyPartial {
    fn field(&self) -> (&'static str, Field) {
        ("partial", value_field(&json!(self)))
    }
}

/// An error's message followed by each cause: no message repeats its source, so none is dropped.
pub(crate) fn error_chain(error: &(dyn StdError + 'static)) -> String {
    let mut text = error.to_string();
    let mut parent = error.source();
    while let Some(source) = parent {
        text.push_str(": ");
        text.push_str(&source.to_string());
        parent = source.source();
    }
    text
}

fn detailed(error: Error, details: Value) -> Error {
    error.with_detail(Details(details))
}

fn with_source_opt(
    error: Error,
    source: Option<impl Into<Box<dyn StdError + Send + Sync>>>,
) -> Error {
    match source {
        Some(source) => error.with_source(source),
        None => error,
    }
}

/// Mark `error` as the primary failure whose private staging could not be removed.
#[must_use]
pub fn cleanup_failed(error: Error, path: PathBuf, cleanup: std::io::Error) -> Error {
    error.with_detail(Cleanup { path, cleanup })
}

/// The request file could not be read as UTF-8.
#[must_use]
pub fn request_read_failed(path: &Path, source: std::io::Error) -> Error {
    let details = json!({ "path": path.to_string_lossy(), "kind": format!("{:?}", source.kind()) });
    detailed(codes::beads_request_read_failed(path.display()), details).with_source(source)
}

/// A direct-pour staging, source or snapshot step failed (`code` names which).
#[must_use]
pub fn direct_failure(code: Code, path: &Path, source: Box<dyn StdError + Send + Sync>) -> Error {
    let cause = source.to_string();
    let details = json!({ "path": path.to_string_lossy(), "cause": cause });
    detailed(Error::new(code, &[&path.display()]), details).with_source(source)
}

/// A template path could not be normalized safely.
#[must_use]
pub fn template_path_invalid(path: &Path, source: Option<std::io::Error>) -> Error {
    with_source_opt(codes::beads_template_path_invalid(path.display()), source)
}

/// Rendering failed, optionally with its underlying cause.
#[must_use]
pub fn render_failed(
    message: impl std::fmt::Display,
    source: Option<Box<dyn StdError + Send + Sync>>,
) -> Error {
    let message = message.to_string();
    // A cause carries the text; the row's own message only names it when there is none.
    let shown = if source.is_some() {
        String::new()
    } else {
        format!(": {message}")
    };
    with_source_opt(codes::beads_render_failed(&shown), source).with_detail(RenderMessage(message))
}

/// `bd where --json` failed or returned unusable output.
#[must_use]
pub fn where_failed(source: Option<Box<dyn StdError + Send + Sync>>) -> Error {
    with_source_opt(codes::beads_where_failed(), source)
}

/// The rendered-formula output path could not be normalized.
#[must_use]
pub fn output_path_invalid(path: &Path, rule: impl std::fmt::Display) -> Error {
    let rule = rule.to_string();
    let details =
        json!({ "field": "rendered_formula", "value": path.to_string_lossy(), "rule": rule });
    let error = codes::beads_output_path_invalid(path.display(), &rule);
    detailed(error, details).with_detail(PathRule {
        path: path.to_path_buf(),
        rule,
    })
}

/// The final output path is a symbolic link and cannot be written safely.
#[must_use]
pub fn output_path_symlink(path: &Path) -> Error {
    codes::beads_output_path_symlink(path.display()).with_detail(PathRule {
        path: path.to_path_buf(),
        rule: String::new(),
    })
}

/// The graph-plan output path cannot be written safely.
#[must_use]
pub fn graph_plan_path_invalid(path: &Path, rule: impl std::fmt::Display) -> Error {
    let rule = rule.to_string();
    let details = json!({ "field": "graph_plan", "value": path.to_string_lossy(), "rule": rule });
    detailed(
        codes::beads_graph_plan_path_invalid(path.display(), rule),
        details,
    )
}

/// A bd stage exceeded the per-stream output capture policy.
#[must_use]
pub fn process_output_limit(stage: BeadStage, limit_bytes: usize) -> Error {
    codes::beads_process_output_limit(stage, limit_bytes).with_detail(stage)
}

/// A Beads variable value contains a byte that cannot be passed in argv.
#[must_use]
pub fn variable_value_invalid(key: impl std::fmt::Display, value: &str) -> Error {
    codes::beads_variable_value_invalid(key, format!("{value:?}"))
}

/// `ParentNotFound` condition from ADR-0023.
#[must_use]
pub fn graph_parent_not_found(parent: &BeadId) -> Error {
    detailed(
        codes::beads_graph_parent_not_found(parent),
        json!({ "parent": parent }),
    )
}

/// `IdInvalid` condition from ADR-0023.
#[must_use]
pub fn graph_id_invalid(field: GraphIdField, value: &str) -> Error {
    detailed(
        codes::beads_graph_id_invalid(field, value, field.rule()),
        json!({ "field": field, "value": value }),
    )
    .with_detail(field)
    .with_field("rule", field.rule())
}

/// `ScopeMismatch` condition from ADR-0023.
#[must_use]
pub fn graph_scope_mismatch(field: GraphIdField, value: &str) -> Error {
    detailed(
        codes::beads_graph_scope_mismatch(field, value),
        json!({ "field": field, "value": value }),
    )
    .with_detail(field)
}

/// `FormulaUnsupported` condition from ADR-0023.
#[must_use]
pub fn graph_formula_unsupported(reason: GraphFormulaUnsupportedReason) -> Error {
    detailed(
        codes::beads_graph_formula_unsupported(reason),
        json!({ "reason": reason }),
    )
}

/// `RelationInvalid` condition from ADR-0023.
#[must_use]
pub fn graph_relation_invalid(index: usize, reason: GraphRelationInvalidReason) -> Error {
    detailed(
        codes::beads_graph_relation_invalid(index, reason),
        json!({ "index": index, "reason": reason }),
    )
}

/// A formula relation-rule sidecar could not be read or expanded.
#[must_use]
pub fn relation_rule_invalid(
    path: &Path,
    reason: RelationRuleInvalidReason,
    detail: &str,
) -> Error {
    let details = json!({ "path": path.to_string_lossy(), "reason": reason, "detail": detail });
    detailed(
        codes::beads_relation_rule_invalid(path.display(), reason, detail),
        details,
    )
    .with_detail(reason)
}

/// `Conflict` condition from ADR-0023.
#[must_use]
pub fn graph_conflict(id: &BeadId, reason: GraphConflictReason) -> Error {
    detailed(
        codes::beads_graph_conflict(id, reason),
        json!({ "id": id, "reason": reason }),
    )
}

/// The existing graph differs from the requested pour.
#[must_use]
pub fn graph_plan_changed(reason: GraphConflictReason, changes: &[GraphChange]) -> Error {
    detailed(
        codes::beads_graph_plan_changed(reason, change_summary(changes)),
        json!({ "reason": reason, "changes": changes }),
    )
}

/// `EdgeConflict` condition from ADR-0023.
#[must_use]
pub fn graph_edge_conflict(conflict: EdgeConflict) -> Error {
    let EdgeConflict {
        from,
        to,
        existing,
        requested,
    } = &conflict;
    let error = codes::beads_graph_edge_conflict(from, to, existing, requested);
    detailed(error, json!(conflict)).with_detail(conflict)
}

/// `EdgeMissing` condition from ADR-0023.
#[must_use]
pub fn graph_edge_missing(edges: Vec<MissingEdge>) -> Error {
    detailed(
        codes::beads_graph_edge_missing(missing_edge_commands(&edges).join("; ")),
        json!({ "edges": edges }),
    )
    .with_detail(MissingEdges(edges))
}

fn graph_status(status: Option<i32>) -> String {
    status.map_or_else(|| "none".to_owned(), |status| status.to_string())
}

/// `ReadFailed` condition from ADR-0023.
#[must_use]
pub fn graph_read_failed(failure: GraphCommand) -> Error {
    let command = format!("{:?}", failure.command);
    let error =
        codes::beads_graph_read_failed(command, graph_status(failure.status), &failure.cause);
    detailed(error, json!(failure)).with_detail(failure)
}

/// `ApplyFailed` condition from ADR-0023.
#[must_use]
pub fn graph_apply_failed(failure: GraphCommand) -> Error {
    let recovery = graph_apply_recovery(&failure.command);
    let command = format!("{:?}", failure.command);
    let status = graph_status(failure.status);
    let error = codes::beads_graph_apply_failed(command, status, &failure.cause, recovery);
    detailed(error, json!(failure)).with_detail(failure)
}

/// `ApplyUnconfirmed` condition from ADR-0023: bd exited 0 but its response
/// could not be consumed, so its transaction may have committed.
#[must_use]
pub fn graph_apply_unconfirmed(command: Vec<String>, cause: String, ids: &[BeadId]) -> Error {
    let details = json!({ "command": command, "cause": cause, "ids": ids });
    let reconcile = unconfirmed_apply_reconcile(ids);
    let error = codes::beads_graph_apply_unconfirmed(format!("{command:?}"), &cause, reconcile);
    detailed(error, details).with_detail(GraphCommand {
        command,
        status: None,
        cause,
    })
}

/// The database cleanliness could not be determined.
#[must_use]
pub fn graph_dirty_unknown(cause: &str, cause_code: &str) -> Error {
    let details = json!({ "reason": "unknown", "cause": cause, "cause_code": cause_code });
    detailed(codes::beads_graph_dirty_unknown(cause), details)
}

/// The database contains uncommitted changes.
#[must_use]
pub fn graph_dirty() -> Error {
    detailed(codes::beads_graph_dirty(), json!({ "reason": "dirty" }))
}

/// Revision stopped after one or more operations.
#[must_use]
pub fn graph_apply_partial(details: GraphApplyPartial) -> Error {
    let recovery = if details.outcome_uncertain {
        messages::PARTIAL_UNCERTAIN_RECOVERY
    } else {
        messages::PARTIAL_RECOVERY
    };
    detailed(
        codes::beads_graph_apply_partial(&details, recovery),
        json!(details),
    )
    .with_detail(details)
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
    sc_error::fill(messages::RECONCILE_IDS, &[&ids])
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

#[cfg(test)]
mod recovery_tests {
    use super::{
        GraphCommand, error_recovery, graph_dirty, graph_dirty_unknown, graph_read_failed,
    };
    use crate::contract::BeadStage;

    #[test]
    fn graph_dirty_text_uses_shared_recovery_with_sentence_case() {
        let errors = [
            graph_dirty(),
            graph_dirty_unknown("probe unavailable", "PROBE_FAILED"),
        ];

        for error in errors {
            let recovery = error_recovery(&error).expect("recovery guidance");
            let display = error.to_string();
            assert!(display.to_lowercase().contains(&recovery.to_lowercase()));
            assert!(display.contains("; run "));
        }
    }

    #[test]
    fn displayed_stage_and_graph_status_are_not_debug_wrapped() {
        let output_limit = super::process_output_limit(BeadStage::Repour, 64).to_string();
        assert!(output_limit.contains("repour"), "{output_limit}");
        assert!(!output_limit.contains("Repour"), "{output_limit}");

        let graph_failure = |status| {
            graph_read_failed(GraphCommand {
                command: vec!["bd".into(), "show".into()],
                status,
                cause: "controlled failure".into(),
            })
        };
        assert!(graph_failure(Some(7)).to_string().contains('7'));
        let signaled = graph_failure(None).to_string();
        assert!(signaled.contains("none"), "{signaled}");
        assert!(!signaled.contains("None"), "{signaled}");
    }
}

#[cfg(test)]
mod detail_field_tests {
    use super::*;
    use crate::revision::GraphField;

    fn field<T: Detail>(detail: &T) -> (&'static str, Value) {
        let (key, value) = detail.field();
        (key, serde_json::from_str(&value.to_json()).unwrap())
    }

    fn bead(value: &str) -> BeadId {
        BeadId::new(value).unwrap()
    }
    fn kind(value: &str) -> GraphDependencyType {
        GraphDependencyType::try_from(value.to_owned()).unwrap()
    }

    #[test]
    fn cleanup_detail_emits_every_field() {
        let detail = Cleanup {
            path: "staging".into(),
            cleanup: std::io::Error::other("cleanup denied"),
        };
        assert_eq!(
            field(&detail),
            (
                "cleanup",
                json!({"path":"staging","cleanup":"cleanup denied"})
            )
        );
    }

    #[test]
    fn render_message_detail_emits_its_text() {
        assert_eq!(
            field(&RenderMessage("render refused".into())),
            ("render_message", json!("render refused"))
        );
    }

    #[test]
    fn path_rule_detail_emits_every_field() {
        assert_eq!(
            field(&PathRule {
                path: "output".into(),
                rule: "must be confined".into()
            }),
            (
                "path_rule",
                json!({"path":"output","rule":"must be confined"})
            )
        );
    }

    #[test]
    fn bead_stage_detail_uses_its_wire_value() {
        assert_eq!(field(&BeadStage::Repour), ("stage", json!("repour")));
    }

    #[test]
    fn graph_identifier_detail_is_text_on_both_error_sites() {
        assert_eq!(field(&GraphIdField::Ref), ("field", json!("ref")));
        let invalid = graph_id_invalid(GraphIdField::Ref, "bad ref");
        let mismatch = graph_scope_mismatch(GraphIdField::Ref, "other");
        let document: Value = serde_json::from_str(&invalid.to_json()).unwrap();
        assert_eq!(document["details"]["field"], "ref");
        assert_eq!(document["details"]["rule"], GraphIdField::Ref.rule());
        let document: Value = serde_json::from_str(&mismatch.to_json()).unwrap();
        assert_eq!(document["details"]["field"], "ref");
        assert!(document["details"].get("rule").is_none());
    }

    #[test]
    fn formula_reason_detail_uses_its_wire_value() {
        assert_eq!(
            field(&GraphFormulaUnsupportedReason::NotUtf8),
            ("reason", json!("not_utf8"))
        );
    }

    #[test]
    fn relation_reason_detail_uses_its_wire_value() {
        assert_eq!(
            field(&GraphRelationInvalidReason::SelfEdge),
            ("reason", json!("self_edge"))
        );
    }

    #[test]
    fn relation_rule_reason_detail_uses_its_wire_value() {
        assert_eq!(
            field(&RelationRuleInvalidReason::UnknownOption),
            ("reason", json!("unknown_option"))
        );
    }

    #[test]
    fn conflict_reason_detail_uses_its_wire_value() {
        assert_eq!(
            field(&GraphConflictReason::NotOwned),
            ("reason", json!("not_owned"))
        );
    }

    #[test]
    fn edge_conflict_detail_emits_every_field() {
        let detail = EdgeConflict {
            from: bead("parent.build"),
            to: bead("parent.test"),
            existing: kind("related"),
            requested: kind("blocks"),
        };
        assert_eq!(
            field(&detail),
            (
                "conflict",
                json!({"from":"parent.build","to":"parent.test","existing":"related","requested":"blocks"})
            )
        );
    }

    #[test]
    fn missing_edges_detail_preserves_order_and_repair_commands() {
        let detail = MissingEdges(vec![
            MissingEdge {
                from: bead("parent.build"),
                to: bead("parent.test"),
                kind: kind("blocks"),
            },
            MissingEdge {
                from: bead("parent.test"),
                to: bead("parent"),
                kind: kind("related"),
            },
        ]);
        assert_eq!(
            field(&detail),
            (
                "missing_edges",
                json!([
                    {"from":"parent.build","to":"parent.test","command":"bd dep add 'parent.build' 'parent.test' --type 'blocks'"},
                    {"from":"parent.test","to":"parent","command":"bd dep add 'parent.test' 'parent' --type 'related'"},
                ])
            )
        );
    }

    #[test]
    fn graph_command_detail_emits_every_field() {
        let detail = GraphCommand {
            command: vec!["bd".into(), "show".into(), "parent".into()],
            status: Some(7),
            cause: "read refused".into(),
        };
        assert_eq!(
            field(&detail),
            (
                "graph_command",
                json!({"command":["bd","show","parent"],"status":7,"cause":"read refused"})
            )
        );
    }

    #[test]
    fn graph_command_status_none_is_null() {
        let detail = GraphCommand {
            command: vec![],
            status: None,
            cause: "signaled".into(),
        };
        assert_eq!(
            field(&detail),
            (
                "graph_command",
                json!({"command":[],"status":null,"cause":"signaled"})
            )
        );
    }

    #[test]
    fn partial_graph_detail_emits_every_field_and_nested_change_values() {
        let runtime_key = ["dynamic", "key"].join("_");
        let detail = GraphApplyPartial {
            applied: vec![GraphChange::FieldChange {
                bead: bead("parent.build"),
                status: "open".into(),
                field: GraphField::Metadata,
                before: json!({runtime_key.clone(): [i64::MIN, u64::MAX, 0.1, null]}),
                after: json!({runtime_key: {"retained":true}}),
            }],
            pending: vec![GraphChange::MarkRemovedNode {
                bead: bead("parent.old"),
                status: "closed".into(),
                remove_command: "bd delete parent.old".into(),
            }],
            outcome_uncertain: true,
            cause_code: "BD_FAILED".into(),
            failed_operation: "update parent.build".into(),
            cause: "write unconfirmed".into(),
        };
        assert_eq!(field(&detail), ("partial", json!(detail)));
    }

    #[test]
    fn document_schema_declares_product_neutral_code_pattern() {
        let schema: Value =
            serde_json::from_str(include_str!("../../sc-error/schema/error-1.json")).unwrap();
        assert_eq!(schema["properties"]["code"]["pattern"], "^[A-Z][A-Z0-9_]*$");
        let document: Value = serde_json::from_str(&codes::beads_graph_dirty().to_json()).unwrap();
        let code = document["code"].as_str().unwrap();
        assert_eq!(code, "BEADS_GRAPH_DIRTY");
        assert!(code.as_bytes()[0].is_ascii_uppercase());
        assert!(
            code.bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        );
    }

    #[test]
    fn transitional_details_round_trip_runtime_keys_and_all_json_values() {
        let key = ["runtime", "key"].join("/");
        let value = json!({key: {"values":[null, true, "text", i64::MIN, u64::MAX, 0.1, 1.0, -0.0], "nested": {"key":"value"}}});
        let detail = Details(value.clone());
        assert_eq!(field(&detail), ("details", value.clone()));
        let document: Value =
            serde_json::from_str(&codes::beads_graph_dirty().with_detail(detail).to_json())
                .unwrap();
        assert_eq!(document["details"]["details"], value);
    }
}
