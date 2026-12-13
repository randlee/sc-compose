use serde::Serialize;

use sc_composer::{Diagnostic, DiagnosticEnvelope};

/// Create the standard JSON diagnostics envelope for CLI payloads.
pub fn envelope<T: Serialize>(
    payload: T,
    diagnostics: Vec<Diagnostic>,
) -> serde_json::Result<serde_json::Value> {
    serde_json::to_value(DiagnosticEnvelope::new(payload, diagnostics))
}

#[cfg(test)]
mod tests {
    use sc_composer::{DIAGNOSTIC_SCHEMA_VERSION, Diagnostic, DiagnosticCode, DiagnosticSeverity};

    use super::envelope;

    #[test]
    fn envelope_reports_serialization_failure() {
        struct Fails;
        impl serde::Serialize for Fails {
            fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom(
                    "intentional serialization failure",
                ))
            }
        }
        let error = envelope(Fails, Vec::new()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("intentional serialization failure")
        );
    }

    #[test]
    fn envelope_success_shape_contains_schema_payload_and_diagnostics() {
        let value = envelope(serde_json::json!({ "ok": true }), Vec::new()).unwrap();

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
        let value = envelope(serde_json::json!({ "valid": false }), diagnostics).unwrap();

        assert_eq!(value["schema_version"], DIAGNOSTIC_SCHEMA_VERSION);
        assert_eq!(value["payload"]["valid"], false);
        assert_eq!(value["diagnostics"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn envelope_dry_run_shape_contains_payload_and_diagnostics() {
        let value = envelope(
            serde_json::json!({
                "would_write": ".prompts/example.md",
                "template": "template.md.j2"
            }),
            Vec::new(),
        )
        .unwrap();

        assert_eq!(value["schema_version"], DIAGNOSTIC_SCHEMA_VERSION);
        assert_eq!(value["payload"]["would_write"], ".prompts/example.md");
        assert!(value["diagnostics"].is_array());
    }
}
