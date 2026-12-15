//! Shared adapter serialization for stable errors and graph recovery details.

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::{Value, json};

use crate::BeadComposeError;
use crate::error::{graph_apply_recovery, messages};

/// Project staging-cleanup warnings into the shared diagnostic envelope.
#[must_use]
pub fn cleanup_diagnostics(warnings: &[crate::BeadDiagnostic]) -> Vec<sc_composer::Diagnostic> {
    let code = sc_composer::DiagnosticCode::WarnBeadsStagingCleanup;
    warnings
        .iter()
        .filter(|warning| warning.code == code.as_str())
        .map(|warning| {
            sc_composer::Diagnostic::new(
                sc_composer::DiagnosticSeverity::Warning,
                code,
                warning.message.clone(),
            )
        })
        .collect()
}

impl Serialize for BeadComposeError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let envelope = error_envelope(self);
        let mut map = serializer.serialize_map(Some(4))?;
        map.serialize_entry("code", &envelope.code)?;
        map.serialize_entry("message", &envelope.message)?;
        map.serialize_entry("details", &envelope.details)?;
        map.serialize_entry("recovery", &envelope.recovery)?;
        map.end()
    }
}

fn error_envelope(error: &BeadComposeError) -> crate::BeadDiagnostic {
    if let BeadComposeError::CleanupFailed { error, .. } = error {
        return error_envelope(error);
    }
    let template = error.spec().recovery;
    let (details, recovery) = match error {
        BeadComposeError::GraphPlanChanged { reason, changes } => (
            Some(json!({ "reason": reason, "changes": changes })),
            template.map(|text| {
                let changes = crate::revision::change_summary(changes);
                sc_composer::msg!(text, reason, changes)
            }),
        ),
        BeadComposeError::GraphApplyFailed { command, .. } => (
            error_details(error),
            Some(graph_apply_recovery(command).to_owned()),
        ),
        BeadComposeError::GraphApplyPartial { details } if details.outcome_uncertain => (
            Some(json!(details)),
            Some(messages::PARTIAL_UNCERTAIN_RECOVERY.to_owned()),
        ),
        _ => (error_details(error), template.map(str::to_owned)),
    };
    crate::BeadDiagnostic {
        code: error.code().to_owned(),
        message: error.to_string(),
        details,
        recovery,
    }
}

fn error_details(error: &BeadComposeError) -> Option<Value> {
    let details = match error {
        BeadComposeError::RequestReadFailed { path, source } => {
            json!({ "path": path.to_string_lossy(), "kind": format!("{:?}", source.kind()) })
        }
        BeadComposeError::DirectStagingFailed { path, source }
        | BeadComposeError::DirectSourceFailed { path, source }
        | BeadComposeError::DirectSnapshotFailed { path, source } => {
            json!({ "path": path.to_string_lossy(), "cause": source.to_string() })
        }
        BeadComposeError::OutputPathInvalid { path, rule } => {
            json!({ "field": "rendered_formula", "value": path.to_string_lossy(), "rule": rule })
        }
        BeadComposeError::GraphPlanPathInvalid { path, rule } => {
            json!({ "field": "graph_plan", "value": path.to_string_lossy(), "rule": rule })
        }
        BeadComposeError::GraphParentNotFound { parent } => json!({ "parent": parent }),
        BeadComposeError::GraphIdInvalid { field, value }
        | BeadComposeError::GraphScopeMismatch { field, value } => {
            json!({ "field": field, "value": value })
        }
        BeadComposeError::GraphFormulaUnsupported { reason } => json!({ "reason": reason }),
        BeadComposeError::GraphRelationInvalid { index, reason } => {
            json!({ "index": index, "reason": reason })
        }
        BeadComposeError::RelationRuleInvalid {
            path,
            reason,
            detail,
        } => json!({ "path": path.to_string_lossy(), "reason": reason, "detail": detail }),
        BeadComposeError::GraphConflict { id, reason } => json!({ "id": id, "reason": reason }),
        BeadComposeError::GraphEdgeConflict {
            from,
            to,
            existing,
            requested,
        } => json!({ "from": from, "to": to, "existing": existing, "requested": requested }),
        BeadComposeError::GraphEdgeMissing { edges } => json!({ "edges": edges }),
        BeadComposeError::GraphReadFailed {
            command,
            status,
            cause,
        }
        | BeadComposeError::GraphApplyFailed {
            command,
            status,
            cause,
        } => json!({ "command": command, "status": status, "cause": cause }),
        BeadComposeError::GraphApplyUnconfirmed {
            command,
            cause,
            ids,
        } => json!({ "command": command, "cause": cause, "ids": ids }),
        BeadComposeError::GraphDirty => json!({"reason": "dirty"}),
        BeadComposeError::GraphDirtyUnknown { cause, cause_code } => {
            json!({"reason": "unknown", "cause": cause, "cause_code": cause_code})
        }
        BeadComposeError::GraphApplyPartial { details } => json!(details),
        _ => return None,
    };
    Some(details)
}

pub(crate) fn diagnostic(error: &BeadComposeError) -> crate::BeadDiagnostic {
    error_envelope(error)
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
        Some(envelope)
    }
}
