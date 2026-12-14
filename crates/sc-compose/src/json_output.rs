use serde::Serialize;

use sc_composer::{DIAGNOSTIC_SCHEMA_VERSION, Diagnostic, DiagnosticEnvelope, DiagnosticSeverity};

/// Create the standard JSON diagnostics envelope for CLI payloads.
pub fn serialize<T: Serialize>(
    payload: T,
    diagnostics: Vec<Diagnostic>,
) -> serde_json::Result<String> {
    serde_json::to_string_pretty(&DiagnosticEnvelope::new(payload, diagnostics))
}

/// Create an error envelope with optional source-cause and recovery-hint details.
pub(crate) fn serialize_error<T: Serialize>(
    payload: T,
    diagnostics: Vec<Diagnostic>,
    causes: &[String],
    hints: &[String],
) -> serde_json::Result<String> {
    if causes.is_empty() && hints.is_empty() {
        return serialize(payload, diagnostics);
    }

    let Some(error_index) = diagnostics
        .iter()
        .position(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
    else {
        return serialize(payload, diagnostics);
    };
    let serialized_diagnostics = diagnostics
        .iter()
        .enumerate()
        .map(|(index, diagnostic)| ErrorDiagnostic {
            diagnostic,
            cause: (index == error_index && !causes.is_empty()).then_some(causes),
            hints: (index == error_index && !hints.is_empty()).then_some(hints),
        })
        .collect();

    serde_json::to_string_pretty(&ErrorEnvelope {
        schema_version: DIAGNOSTIC_SCHEMA_VERSION,
        payload,
        diagnostics: serialized_diagnostics,
    })
}

#[derive(Serialize)]
struct ErrorEnvelope<'a, T> {
    schema_version: &'static str,
    payload: T,
    diagnostics: Vec<ErrorDiagnostic<'a>>,
}

#[derive(Serialize)]
struct ErrorDiagnostic<'a> {
    #[serde(flatten)]
    diagnostic: &'a Diagnostic,
    #[serde(skip_serializing_if = "Option::is_none")]
    cause: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hints: Option<&'a [String]>,
}

#[cfg(test)]
mod tests {
    use sc_composer::{DIAGNOSTIC_SCHEMA_VERSION, Diagnostic, DiagnosticCode, DiagnosticSeverity};

    fn envelope<T: serde::Serialize>(
        payload: T,
        diagnostics: Vec<Diagnostic>,
    ) -> serde_json::Value {
        serde_json::from_str(&super::serialize(payload, diagnostics).unwrap()).unwrap()
    }

    #[test]
    fn envelope_success_shape_contains_schema_payload_and_diagnostics() {
        let value = envelope(serde_json::json!({ "ok": true }), Vec::new());

        assert_eq!(value["schema_version"], DIAGNOSTIC_SCHEMA_VERSION);
        assert_eq!(value["payload"]["ok"], true);
        assert!(value["diagnostics"].is_array());
    }

    #[test]
    fn envelope_error_shape_contains_diagnostics_array() {
        let diagnostics = vec![Diagnostic::new(
            DiagnosticSeverity::Error,
            DiagnosticCode::ErrValMissingRequired,
            "missing required variable: name",
        )];
        let value = envelope(serde_json::json!({ "valid": false }), diagnostics);

        assert_eq!(value["schema_version"], DIAGNOSTIC_SCHEMA_VERSION);
        assert_eq!(value["payload"]["valid"], false);
        assert_eq!(value["diagnostics"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn error_details_are_omitted_when_empty() {
        let diagnostics = vec![Diagnostic::new(
            DiagnosticSeverity::Error,
            DiagnosticCode::ErrConfigParse,
            "bad config",
        )];
        let standard = super::serialize(serde_json::json!({}), diagnostics.clone()).unwrap();
        let error = super::serialize_error(serde_json::json!({}), diagnostics, &[], &[]).unwrap();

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
        let value: serde_json::Value = serde_json::from_str(
            &super::serialize_error(
                serde_json::json!({}),
                diagnostics,
                &["source failure".to_owned()],
                &["inspect config".to_owned()],
            )
            .unwrap(),
        )
        .unwrap();

        assert!(value["diagnostics"][0].get("cause").is_none());
        assert_eq!(value["diagnostics"][1]["cause"][0], "source failure");
        assert_eq!(value["diagnostics"][1]["hints"][0], "inspect config");
    }

    #[test]
    fn envelope_dry_run_shape_contains_payload_and_diagnostics() {
        let value = envelope(
            serde_json::json!({
                "would_write": ".prompts/example.md",
                "template": "template.md.j2"
            }),
            Vec::new(),
        );

        assert_eq!(value["schema_version"], DIAGNOSTIC_SCHEMA_VERSION);
        assert_eq!(value["payload"]["would_write"], ".prompts/example.md");
        assert!(value["diagnostics"].is_array());
    }
}
