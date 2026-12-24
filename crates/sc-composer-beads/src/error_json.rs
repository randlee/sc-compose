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

impl crate::BeadDiagnostic {
    /// The one human presentation of a diagnostic: CODE: message.
    #[must_use]
    pub fn coded_message(&self) -> String {
        format!("{}: {}", self.code, self.message)
    }

    /// Convert a native error to its canonical diagnostic.
    #[must_use]
    pub fn from_error(error: &BeadComposeError) -> Self {
        let document = crate::contract::ErrorDocument::from_error(error);
        let details = serde_json::from_str::<serde_json::Value>(document.0.get())
            .ok()
            .and_then(|value| value.get("details").cloned())
            .filter(|details| details.as_object().is_some_and(|v| !v.is_empty()));
        Self {
            code: error.code().wire().to_owned(),
            message: error.message().into_owned(),
            details,
            recovery: error_recovery(error),
            error: Some(document),
        }
    }

    /// Retain a refused receipt's structured diagnostic when available.
    #[must_use]
    pub fn refused(error: &BeadComposeError) -> Option<Self> {
        crate::error::is_code(
            error,
            &[
                codes::BEADS_GRAPH_ID_INVALID,
                codes::BEADS_GRAPH_PLAN_PATH_INVALID,
            ],
        )
        .then(|| Self::from_error(error))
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
    fn from_error_keeps_the_document_when_details_exceed_the_parser_depth() {
        let mut nested = sc_error::Field::Null;
        for _ in 0..127 {
            nested = sc_error::Field::List(vec![nested]);
        }
        let error = sc_error::Error::internal("deep details").with_field("nested", nested);
        let expected = crate::contract::ErrorDocument::from_error(&error);
        let diagnostic = BeadDiagnostic::from_error(&error);
        assert_eq!(diagnostic.details, None);
        assert_eq!(diagnostic.error, Some(expected));
    }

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
