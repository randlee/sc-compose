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
    if let BeadComposeError::CleanupFailed { error, .. } = error {
        return error_envelope(error);
    }
    let context = match error {
        BeadComposeError::RequestReadFailed { path, source } => Some((
            json!({ "path": path.to_string_lossy(), "kind": format!("{:?}", source.kind()) }),
            "Check that the request path names an existing UTF-8 JSON file and that you have permission to read it.",
        )),
        BeadComposeError::DirectStagingFailed { path, source }
        | BeadComposeError::DirectSourceFailed { path, source }
        | BeadComposeError::DirectSnapshotFailed { path, source } => Some((
            json!({ "path": path.to_string_lossy(), "cause": source.to_string() }),
            "Check the reported path, source includes, and filesystem permissions, then retry.",
        )),
        BeadComposeError::OutputPathInvalid { path, rule } => Some((
            json!({ "field": "rendered_formula", "value": path.to_string_lossy(), "rule": rule }),
            "Choose a rendered_formula path whose parent directory exists inside working_directory.",
        )),
        BeadComposeError::GraphPlanPathInvalid { path, rule } => Some((
            json!({ "field": "graph_plan", "value": path.to_string_lossy(), "rule": rule }),
            "Choose a writable graph plan path beside rendered_formula.",
        )),
        _ => graph_error_context(error),
    };
    let (details, recovery) = match (error, context) {
        (BeadComposeError::GraphPlanChanged { reason, changes }, _) => (
            Some(json!({ "reason": reason, "changes": changes })),
            Some(format!(
                "The existing graph conflicts because {reason}: {}. Run sc-compose bead repour FORMULA --root ROOT (or sc-compose bead repour --request REQUEST for an attachment) with the original target to apply the intended revision.",
                crate::revision::change_summary(changes)
            )),
        ),
        (_, Some((details, recovery))) => (Some(details), Some(recovery.to_owned())),
        (_, None) => (None, None),
    };
    ErrorEnvelope {
        code: error.code(),
        message: error.to_string(),
        details,
        recovery,
    }
}

fn graph_error_context(error: &BeadComposeError) -> Option<(Value, &'static str)> {
    match error {
        BeadComposeError::GraphParentNotFound { parent } => Some((
            json!({ "parent": parent }),
            "Create the parent or name an existing bead.",
        )),
        BeadComposeError::GraphIdInvalid { field, value } => Some((
            json!({ "field": field, "value": value }),
            "Correct the identifier according to the named field's grammar.",
        )),
        BeadComposeError::GraphScopeMismatch { field, value } => Some((
            json!({ "field": field, "value": value }),
            "Make compose_variables agree with the top-level parent and ref.",
        )),
        BeadComposeError::GraphFormulaUnsupported { reason } => Some((
            json!({ "reason": reason }),
            "Express the unsupported construct in the template or use registry pour.",
        )),
        BeadComposeError::GraphRelationInvalid { index, reason } => Some((
            json!({ "index": index, "reason": reason }),
            "Correct the relation at the reported zero-based index.",
        )),
        BeadComposeError::RelationRuleInvalid {
            path,
            reason,
            detail,
        } => Some((
            json!({ "path": path.to_string_lossy(), "reason": reason, "detail": detail }),
            "Correct the named relation sidecar or supply the required Beads variables, then retry.",
        )),
        BeadComposeError::GraphConflict { id, reason } => Some((
            json!({ "id": id, "reason": reason }),
            "Inspect the named bead ownership or use a new ref.",
        )),
        BeadComposeError::GraphEdgeConflict {
            from,
            to,
            existing,
            requested,
        } => Some((
            json!({ "from": from, "to": to, "existing": existing, "requested": requested }),
            "Inspect the existing edge or change the relation.",
        )),
        BeadComposeError::GraphEdgeMissing { edges } => Some((
            json!({ "edges": edges }),
            "For each missing edge, run bd dep add <from> <to> --type <type>, then retry.",
        )),
        BeadComposeError::GraphReadFailed {
            command,
            status,
            cause,
        } => Some((
            json!({ "command": command, "status": status, "cause": cause }),
            "Fix the bd read or preview failure and retry; no graph write was attempted.",
        )),
        BeadComposeError::GraphApplyFailed {
            command,
            status,
            cause,
        } => Some((
            json!({ "command": command, "status": status, "cause": cause }),
            crate::error::graph_apply_recovery(command),
        )),
        BeadComposeError::GraphApplyUnconfirmed {
            command,
            cause,
            ids,
        } => Some((
            json!({ "command": command, "cause": cause, "ids": ids }),
            "bd exited 0, so beads may have been created. Reconcile before pouring again: run bd show on the listed ids (bd list when none are listed); a retry can create a second molecule.",
        )),
        _ => revision_error_context(error),
    }
}

fn revision_error_context(error: &BeadComposeError) -> Option<(Value, &'static str)> {
    match error {
        BeadComposeError::GraphDirty => Some((
            json!({"reason": "dirty"}),
            "Run bd dolt commit or use --allow-uncommitted.",
        )),
        BeadComposeError::GraphDirtyUnknown { cause, cause_code } => Some((
            json!({"reason": "unknown", "cause": cause, "cause_code": cause_code}),
            "Run bd dolt commit or use --allow-uncommitted.",
        )),
        BeadComposeError::GraphApplyPartial { details } => Some((
            json!(details),
            if details.outcome_uncertain {
                "Reconcile the uncertain operation and rerun repour."
            } else {
                "Fix bd and rerun repour to complete the remaining changes."
            },
        )),
        _ => None,
    }
}

fn diagnostic_from_envelope(envelope: ErrorEnvelope<'_>) -> crate::BeadDiagnostic {
    crate::BeadDiagnostic {
        code: envelope.code.into(),
        message: envelope.message,
        details: envelope.details,
        recovery: envelope.recovery,
    }
}

pub(crate) fn diagnostic(error: &BeadComposeError) -> crate::BeadDiagnostic {
    diagnostic_from_envelope(error_envelope(error))
}

impl crate::BeadDiagnostic {
    /// Convert a native error to its canonical diagnostic, including identifier rules.
    #[must_use]
    pub fn from_error(error: &BeadComposeError) -> Self {
        if let BeadComposeError::CleanupFailed { error, .. } = error {
            return Self::from_error(error);
        }
        Self::graph_id_invalid(error).unwrap_or_else(|| diagnostic(error))
    }

    /// Retain a refused receipt's structured diagnostic when available.
    #[must_use]
    pub fn refused(error: &BeadComposeError) -> Option<Self> {
        match error {
            BeadComposeError::GraphIdInvalid { .. } => Self::graph_id_invalid(error),
            BeadComposeError::GraphPlanPathInvalid { .. } => Some(diagnostic(error)),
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
        Some(diagnostic_from_envelope(envelope))
    }
}
