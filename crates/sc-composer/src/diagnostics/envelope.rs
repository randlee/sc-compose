use serde::{Deserialize, Serialize};

use super::{DIAGNOSTIC_SCHEMA_VERSION, Diagnostic};

/// Versioned top-level diagnostics envelope used by JSON outputs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticEnvelope<T, D = Diagnostic> {
    /// Stable schema version string.
    pub schema_version: String,
    /// Envelope payload supplied by the caller.
    pub payload: T,
    /// Diagnostics emitted alongside the payload.
    pub diagnostics: Vec<D>,
}

impl<T, D> DiagnosticEnvelope<T, D> {
    /// Create a versioned diagnostics envelope for a payload.
    #[must_use]
    pub fn new(payload: T, diagnostics: Vec<D>) -> Self {
        Self {
            schema_version: DIAGNOSTIC_SCHEMA_VERSION.to_owned(),
            payload,
            diagnostics,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::{DIAGNOSTIC_SCHEMA_VERSION, Diagnostic, DiagnosticEnvelope, DiagnosticSeverity};

    #[test]
    fn diagnostic_serde_round_trips_wire() {
        let original = Diagnostic::new(
            DiagnosticSeverity::Error,
            crate::codes::ERR_CONFIG_PARSE,
            "invalid",
        );
        let value = serde_json::to_value(&original).unwrap();
        assert_eq!(value["code"], "ERR_CONFIG_PARSE");
        let restored: Diagnostic = serde_json::from_value(value).unwrap();
        assert_eq!(restored, original);
    }

    #[test]
    fn diagnostic_standard_code_round_trips() {
        let original = Diagnostic::new(
            DiagnosticSeverity::Error,
            sc_error::standard::ERR_ARGUMENT,
            "bad value",
        );
        let json = serde_json::to_string(&original).unwrap();
        assert_eq!(serde_json::from_str::<Diagnostic>(&json).unwrap(), original);
    }

    #[test]
    fn diagnostic_unknown_wire_is_a_serde_error() {
        let original = Diagnostic::new(
            DiagnosticSeverity::Error,
            crate::codes::ERR_CONFIG_PARSE,
            "invalid",
        );
        let mut value = serde_json::to_value(original).unwrap();
        value["code"] = serde_json::json!("WARN_CONFIG_UNKNOWN_KEY");
        serde_json::from_value::<Diagnostic>(value).unwrap_err();
    }

    #[test]
    fn public_diagnostics_facade_names_remain_stable() {
        assert_eq!(DIAGNOSTIC_SCHEMA_VERSION, "1");

        let diagnostic = Diagnostic::new(
            DiagnosticSeverity::Info,
            crate::codes::INFO_VAL_DEFAULT_USED,
            "default used",
        );
        let envelope: DiagnosticEnvelope<()> = DiagnosticEnvelope::new((), vec![diagnostic]);

        assert_eq!(envelope.diagnostics.len(), 1);
    }

    #[test]
    fn envelope_new_defaults_remain_schema_compatible() {
        let envelope: DiagnosticEnvelope<_> =
            DiagnosticEnvelope::new(json!({"ok": true}), Vec::new());

        assert_eq!(envelope.schema_version, "1");
        assert_eq!(envelope.payload, json!({"ok": true}));
        assert!(envelope.diagnostics.is_empty());
        assert_eq!(
            serde_json::to_value(envelope).unwrap(),
            json!({
                "schema_version": "1",
                "payload": {"ok": true},
                "diagnostics": [],
            })
        );
    }

    #[test]
    fn serialized_shape_and_schema_version_are_stable() {
        let envelope = DiagnosticEnvelope::new(
            json!({"ok": false}),
            vec![Diagnostic::new(
                DiagnosticSeverity::Error,
                crate::codes::ERR_CONFIG_PARSE,
                "bad config",
            )],
        );
        let value = serde_json::to_value(envelope).unwrap();
        assert_eq!(value["schema_version"], DIAGNOSTIC_SCHEMA_VERSION);
        assert_eq!(value["payload"], json!({"ok": false}));
        assert_eq!(value["diagnostics"][0]["severity"], "error");
        assert_eq!(value["diagnostics"][0]["code"], "ERR_CONFIG_PARSE");
        assert_eq!(value["diagnostics"][0]["path"], serde_json::Value::Null);
        assert_eq!(value["diagnostics"][0]["line"], serde_json::Value::Null);
        assert_eq!(value["diagnostics"][0]["column"], serde_json::Value::Null);
        assert_eq!(value["diagnostics"][0]["include_chain"], json!([]));
    }
}
