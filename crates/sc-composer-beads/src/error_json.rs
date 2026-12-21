//! Shared adapter serialization for stable errors and graph recovery details.

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::BeadComposeError;
use crate::codes;
use crate::error::{Details, error_code, error_recovery};

/// Project staging-cleanup warnings into the shared diagnostic envelope.
#[must_use]
pub fn cleanup_diagnostics(warnings: &[crate::BeadDiagnostic]) -> Vec<sc_composer::Diagnostic> {
    let code = sc_composer::codes::WARN_BEADS_STAGING_CLEANUP;
    warnings
        .iter()
        .filter(|warning| warning.code == code.wire())
        .map(|warning| {
            sc_composer::Diagnostic::new(
                sc_composer::DiagnosticSeverity::Warning,
                code,
                warning.message.clone(),
            )
        })
        .collect()
}

/// Serializes an error as the stable `{code, message, details, recovery}` object.
///
/// `details` and `recovery` are `null` for an error without structured context.
#[derive(Clone, Copy, Debug)]
pub struct ErrorJson<'a>(pub &'a BeadComposeError);

impl Serialize for ErrorJson<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let envelope = error_envelope(self.0);
        let mut map = serializer.serialize_map(Some(4))?;
        map.serialize_entry("code", &envelope.code)?;
        map.serialize_entry("message", &envelope.message)?;
        map.serialize_entry("details", &envelope.details)?;
        map.serialize_entry("recovery", &envelope.recovery)?;
        map.end()
    }
}

fn error_envelope(error: &BeadComposeError) -> crate::BeadDiagnostic {
    crate::BeadDiagnostic {
        code: error_code(error).to_owned(),
        message: error.to_string(),
        details: error.detail::<Details>().map(|details| details.0.clone()),
        recovery: error_recovery(error),
    }
}

impl crate::BeadDiagnostic {
    /// The one human presentation of a diagnostic: CODE: message.
    #[must_use]
    pub fn coded_message(&self) -> String {
        format!("{}: {}", self.code, self.message)
    }

    /// Convert a native error to its canonical diagnostic, including identifier rules.
    #[must_use]
    pub fn from_error(error: &BeadComposeError) -> Self {
        Self::graph_id_invalid(error).unwrap_or_else(|| error_envelope(error))
    }

    /// Retain a refused receipt's structured diagnostic when available.
    #[must_use]
    pub fn refused(error: &BeadComposeError) -> Option<Self> {
        match error.code() {
            code if code == codes::BEADS_GRAPH_ID_INVALID => Self::graph_id_invalid(error),
            code if code == codes::BEADS_GRAPH_PLAN_PATH_INVALID => Some(error_envelope(error)),
            _ => None,
        }
    }

    /// Retain a canonical identifier diagnostic, including its native rule.
    /// Returns `None` for errors outside the identifier-refusal contract.
    #[must_use]
    pub fn graph_id_invalid(error: &BeadComposeError) -> Option<Self> {
        if error.code() != codes::BEADS_GRAPH_ID_INVALID {
            return None;
        }
        let field = error.detail::<crate::GraphIdField>()?;
        let mut envelope = error_envelope(error);
        envelope
            .details
            .as_mut()?
            .as_object_mut()?
            .insert("rule".into(), Value::String(field.rule().into()));
        Some(envelope)
    }
}

impl From<&sc_composer::Diagnostic> for crate::BeadDiagnostic {
    fn from(diagnostic: &sc_composer::Diagnostic) -> Self {
        Self {
            code: diagnostic.code.wire().to_owned(),
            message: diagnostic.message.clone(),
            details: None,
            recovery: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::BeadDiagnostic;

    #[test]
    fn coded_message_is_wire_code_colon_message() {
        let warning = BeadDiagnostic {
            code: "WARN_BEADS_STAGING_CLEANUP".into(),
            message: "m".into(),
            details: None,
            recovery: None,
        };
        assert_eq!(warning.coded_message(), "WARN_BEADS_STAGING_CLEANUP: m");
    }

    #[test]
    fn diagnostic_projection_keeps_code_and_message() {
        let d = sc_composer::Diagnostic::new(
            sc_composer::DiagnosticSeverity::Error,
            sc_composer::codes::ERR_VAL_MISSING_REQUIRED,
            "missing required variable: title",
        );
        assert_eq!(
            BeadDiagnostic::from(&d),
            BeadDiagnostic {
                code: "ERR_VAL_MISSING_REQUIRED".into(),
                message: "missing required variable: title".into(),
                details: None,
                recovery: None
            }
        );
    }
}
