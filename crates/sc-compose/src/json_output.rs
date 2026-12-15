use serde::Serialize;

use sc_composer::{Diagnostic, DiagnosticEnvelope};

/// Create the standard JSON diagnostics envelope for CLI payloads.
pub fn serialize<T: Serialize>(
    payload: T,
    diagnostics: Vec<Diagnostic>,
) -> serde_json::Result<String> {
    serde_json::to_string_pretty(&DiagnosticEnvelope::new(payload, diagnostics))
}

#[cfg(test)]
mod tests {
    use sc_composer::{Diagnostic, DiagnosticCode, DiagnosticSeverity};

    #[test]
    fn error_details_are_omitted_when_empty() {
        let diagnostics = vec![Diagnostic::new(
            DiagnosticSeverity::Error,
            DiagnosticCode::ErrConfigParse,
            "bad config",
        )];
        let standard = super::serialize(serde_json::json!({}), diagnostics.clone()).unwrap();
        let mut diagnostics = diagnostics;
        sc_composer::DiagnosticEnvelope::<serde_json::Value>::attach_error_details(
            &mut diagnostics,
            &[],
            &[],
        );
        let error = super::serialize(serde_json::json!({}), diagnostics).unwrap();

        assert_eq!(error, standard);
    }

    #[test]
    fn error_details_attach_to_error_diagnostic_after_context_warnings() {
        let diagnostics = vec![
            Diagnostic::new(
                DiagnosticSeverity::Warning,
                DiagnosticCode::WarnConfigUnknownKey,
                "unknown config key",
            ),
            Diagnostic::new(
                DiagnosticSeverity::Error,
                DiagnosticCode::ErrConfigParse,
                "bad config",
            ),
        ];
        let mut diagnostics = diagnostics;
        sc_composer::DiagnosticEnvelope::<serde_json::Value>::attach_error_details(
            &mut diagnostics,
            &["source failure".to_owned()],
            &["inspect config".to_owned()],
        );
        let value: serde_json::Value =
            serde_json::from_str(&super::serialize(serde_json::json!({}), diagnostics).unwrap())
                .unwrap();

        assert!(value["diagnostics"][0].get("cause").is_none());
        assert_eq!(value["diagnostics"][1]["cause"][0], "source failure");
        assert_eq!(value["diagnostics"][1]["hints"][0], "inspect config");
    }
}
