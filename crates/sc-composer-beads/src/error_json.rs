//! Shared adapter serialization for stable errors and graph recovery details.

use serde::{Serialize, Serializer};
use serde_json::{Value, json};

use crate::BeadComposeError;

#[derive(Serialize)]
struct ErrorEnvelope<'a> {
    code: &'a str,
    message: String,
    details: Option<Value>,
    recovery: Option<String>,
}

impl Serialize for BeadComposeError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        error_envelope(self).serialize(serializer)
    }
}

fn error_envelope(error: &BeadComposeError) -> ErrorEnvelope<'static> {
    let context = match error {
        BeadComposeError::RequestReadFailed { path, source } => Some((
            json!({ "path": path.to_string_lossy(), "kind": format!("{:?}", source.kind()) }),
            "Check that the request path names an existing UTF-8 JSON file and that you have permission to read it.".into(),
        )),
        BeadComposeError::DirectStagingFailed { path, source }
        | BeadComposeError::DirectSourceFailed { path, source }
        | BeadComposeError::DirectSnapshotFailed { path, source } => Some((
            json!({ "path": path.to_string_lossy(), "cause": source.to_string() }),
            "Check the reported path, source includes, and filesystem permissions, then retry.".into(),
        )),
        BeadComposeError::OutputPathInvalid { path, rule } => Some((
            json!({ "field": "rendered_formula", "value": path.to_string_lossy(), "rule": rule }),
            "Choose a rendered_formula path whose parent directory exists inside working_directory.".into(),
        )),
        BeadComposeError::GraphPlanPathInvalid { path, rule } => Some((
            json!({ "field": "graph_plan", "value": path.to_string_lossy(), "rule": rule }),
            "Choose a writable graph plan path beside rendered_formula.".into(),
        )),
        _ => graph_error_context(error),
    };
    let (details, recovery) = match context {
        Some((details, recovery)) => (Some(details), Some(recovery)),
        None => (None, None),
    };
    ErrorEnvelope {
        code: error.code(),
        message: error.to_string(),
        details,
        recovery,
    }
}

fn graph_error_context(error: &BeadComposeError) -> Option<(Value, String)> {
    match error {
        BeadComposeError::GraphParentNotFound { parent } => Some((
            json!({ "parent": parent }),
            "Create the parent or name an existing bead.".into(),
        )),
        BeadComposeError::GraphIdInvalid { field, value } => Some((
            json!({ "field": field, "value": value }),
            "Correct the identifier according to the named field's grammar.".into(),
        )),
        BeadComposeError::GraphScopeMismatch { field, value } => Some((
            json!({ "field": field, "value": value }),
            "Make compose_variables agree with the top-level parent and ref.".into(),
        )),
        BeadComposeError::GraphFormulaUnsupported { reason } => Some((
            json!({ "reason": reason }),
            "Express the unsupported construct in the template or use registry pour.".into(),
        )),
        BeadComposeError::GraphRelationInvalid { index, reason } => Some((
            json!({ "index": index, "reason": reason }),
            "Correct the relation at the reported zero-based index.".into(),
        )),
        BeadComposeError::GraphConflict { id, reason } => Some((
            json!({ "id": id, "reason": reason }),
            "Inspect the named bead ownership or use a new ref.".into(),
        )),
        BeadComposeError::GraphEdgeConflict {
            from,
            to,
            existing,
            requested,
        } => Some((
            json!({ "from": from, "to": to, "existing": existing, "requested": requested }),
            "Inspect the existing edge or change the relation.".into(),
        )),
        BeadComposeError::GraphEdgeMissing { edges } => Some((
            json!({ "edges": edges }),
            "For each missing edge, run bd dep add <from> <to> --type <type>, then retry.".into(),
        )),
        BeadComposeError::GraphReadFailed {
            command,
            status,
            cause,
        } => Some((
            json!({ "command": command, "status": status, "cause": cause }),
            "Fix the bd read or preview failure and retry; no graph write was attempted.".into(),
        )),
        BeadComposeError::GraphApplyFailed {
            command,
            status,
            cause,
        } => Some((
            json!({ "command": command, "status": status, "cause": cause }),
            crate::error::graph_apply_recovery(command).into(),
        )),
        BeadComposeError::GraphApplyUnconfirmed {
            command,
            cause,
            ids,
        } => Some((
            json!({ "command": command, "cause": cause, "ids": ids }),
            "bd exited 0, so beads may have been created. Reconcile before pouring again: run bd show on the listed ids (bd list when none are listed); a retry can create a second molecule.".into(),
        )),
        _ => revision_error_context(error),
    }
}

fn revision_error_context(error: &BeadComposeError) -> Option<(Value, String)> {
    match error {
        BeadComposeError::GraphPlanChanged { reason, changes } => Some((
            json!({ "reason": reason, "changes": changes }),
            format!(
                "The existing graph conflicts because {reason}: {}. Run sc-compose bead repour FORMULA --root ROOT (or sc-compose bead repour --request REQUEST for an attachment) with the original target to apply the intended revision.",
                crate::revision::change_summary(changes)
            ),
        )),
        BeadComposeError::GraphDirty => Some((
            json!({"reason": "dirty"}),
            "Run bd dolt commit or use --allow-uncommitted.".into(),
        )),
        BeadComposeError::GraphDirtyUnknown { cause, cause_code } => Some((
            json!({"reason": "unknown", "cause": cause, "cause_code": cause_code}),
            "Run bd dolt commit or use --allow-uncommitted.".into(),
        )),
        BeadComposeError::GraphApplyPartial { details } => Some((
            json!(details),
            if details.outcome_uncertain {
                "Reconcile the uncertain operation and rerun repour.".into()
            } else {
                "Fix bd and rerun repour to complete the remaining changes.".into()
            },
        )),
        _ => None,
    }
}

impl From<ErrorEnvelope<'_>> for crate::BeadDiagnostic {
    fn from(envelope: ErrorEnvelope<'_>) -> Self {
        Self {
            code: envelope.code.into(),
            message: envelope.message,
            details: envelope.details,
            recovery: envelope.recovery,
        }
    }
}

impl crate::BeadDiagnostic {
    /// Retain a refused receipt's structured diagnostic when available.
    #[must_use]
    pub fn refused(error: &BeadComposeError) -> Option<Self> {
        match error {
            BeadComposeError::GraphIdInvalid { .. } => Self::graph_id_invalid(error),
            BeadComposeError::GraphPlanPathInvalid { .. } => {
                let envelope = error_envelope(error);
                Some(envelope.into())
            }
            _ => None,
        }
    }

    /// Retain a canonical identifier diagnostic, including its native rule.
    /// Returns `None` for errors outside the identifier-refusal contract.
    #[must_use]
    pub fn graph_id_invalid(error: &BeadComposeError) -> Option<Self> {
        let BeadComposeError::GraphIdInvalid { field, .. } = error else {
            return None;
        };
        let mut envelope = error_envelope(error);
        envelope
            .details
            .as_mut()?
            .as_object_mut()?
            .insert("rule".into(), Value::String(field.rule().into()));
        Some(envelope.into())
    }
}

#[cfg(test)]
mod tests {
    use crate::{BeadComposeError, BeadDiagnostic, GraphConflictReason, GraphIdField};
    use serde_json::json;

    #[test]
    fn error_recovery_and_refused_diagnostics_keep_the_wire_contract() {
        let error = BeadComposeError::GraphPlanChanged {
            reason: GraphConflictReason::PlanChanged,
            changes: vec![],
        };
        let encoded = serde_json::to_value(&error).unwrap();
        assert_eq!(
            encoded["details"],
            json!({"reason": "plan_changed", "changes": []})
        );
        assert_eq!(
            encoded["recovery"],
            "The existing graph conflicts because plan_changed: . Run sc-compose bead repour FORMULA --root ROOT (or sc-compose bead repour --request REQUEST for an attachment) with the original target to apply the intended revision."
        );

        let error = BeadComposeError::GraphPlanPathInvalid {
            path: "blocked.graph.json".into(),
            rule: "blocked".into(),
        };
        assert_eq!(
            serde_json::to_value(BeadDiagnostic::refused(&error).unwrap()).unwrap(),
            serde_json::to_value(&error).unwrap()
        );
        let error = BeadComposeError::GraphIdInvalid {
            field: GraphIdField::Step,
            value: "bad-step".into(),
        };
        let mut expected = serde_json::to_value(&error).unwrap();
        expected["details"]["rule"] = json!(GraphIdField::Step.rule());
        assert_eq!(
            serde_json::to_value(BeadDiagnostic::graph_id_invalid(&error).unwrap()).unwrap(),
            expected
        );
        let error = BeadComposeError::UnknownSchema {
            actual: "unknown".into(),
        };
        assert_eq!(
            serde_json::to_value(&error).unwrap()["recovery"],
            json!(null)
        );
    }
}
