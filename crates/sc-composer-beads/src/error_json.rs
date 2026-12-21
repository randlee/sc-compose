//! Shared adapter serialization for stable errors and graph recovery details.

use crate::BeadComposeError;
use crate::codes;
use crate::error::error_recovery;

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

fn error_envelope(error: &BeadComposeError) -> crate::BeadDiagnostic {
    let document = crate::contract::ErrorDocument::from_error(error);
    let value: serde_json::Value =
        serde_json::from_str(document.0.get()).expect("error document is JSON");
    let details = value
        .get("details")
        .filter(|details| details.as_object().is_some_and(|v| !v.is_empty()))
        .cloned();
    crate::BeadDiagnostic {
        code: error.code().wire().to_owned(),
        message: error.message().to_owned(),
        details,
        recovery: error_recovery(error),
        error: Some(document),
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
        error.detail::<crate::GraphIdField>()?;
        Some(error_envelope(error))
    }
}

impl From<&sc_composer::Diagnostic> for crate::BeadDiagnostic {
    fn from(diagnostic: &sc_composer::Diagnostic) -> Self {
        Self {
            code: diagnostic.code.wire().to_owned(),
            message: diagnostic.message.clone(),
            details: None,
            recovery: None,
            error: None,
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
            error: None,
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
                recovery: None,
                error: None
            }
        );
    }
}
