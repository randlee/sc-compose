use serde::{Deserialize, Serialize};

use super::{DIAGNOSTIC_SCHEMA_VERSION, Diagnostic};

/// Versioned top-level diagnostics envelope used by JSON outputs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticEnvelope<T> {
    /// Stable schema version string.
    pub schema_version: String,
    /// Envelope payload supplied by the caller.
    pub payload: T,
    /// Diagnostics emitted alongside the payload.
    pub diagnostics: Vec<Diagnostic>,
}

impl<T> DiagnosticEnvelope<T> {
    /// Attach causes and hints to the first error diagnostic, if present.
    ///
    /// A cause already printed at the end of its message is removed there so
    /// the structured cause is presented exactly once.
    pub fn attach_error_details(
        diagnostics: &mut [Diagnostic],
        causes: &[String],
        hints: &[String],
    ) {
        if let Some(diagnostic) = diagnostics
            .iter_mut()
            .find(|d| d.severity == super::DiagnosticSeverity::Error)
        {
            for cause in causes.iter().rev() {
                let suffix = format!(": {cause}");
                while let Some(message) = diagnostic.message.strip_suffix(&suffix) {
                    diagnostic.message = message.to_owned();
                }
            }
            diagnostic.cause = (!causes.is_empty()).then(|| causes.to_vec());
            if !hints.is_empty() {
                diagnostic.hints = Some(hints.to_vec());
            }
        }
    }

    /// Create a versioned diagnostics envelope for a payload.
    #[must_use]
    pub fn new(payload: T, diagnostics: Vec<Diagnostic>) -> Self {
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
    fn error_details_are_optional_and_do_not_duplicate_cause() {
        let mut diagnostics = vec![
            Diagnostic::new(
                DiagnosticSeverity::Warning,
                crate::codes::WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY,
                "warning",
            ),
            Diagnostic::new(
                DiagnosticSeverity::Error,
                crate::codes::ERR_CONFIG_READ,
                "open failed: missing: missing",
            ),
        ];
        DiagnosticEnvelope::<serde_json::Value>::attach_error_details(
            &mut diagnostics,
            &["missing".to_owned()],
            &["inspect".to_owned()],
        );
        let envelope = DiagnosticEnvelope::new(json!({}), diagnostics);
        let value = serde_json::to_value(&envelope).unwrap();
        assert!(value["diagnostics"][0].get("cause").is_none());
        assert_eq!(
            value["diagnostics"][0]["hints"],
            json!([crate::codes::WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY.hint()])
        );
        assert_eq!(value["diagnostics"][1]["message"], "open failed");
        assert_eq!(value["diagnostics"][1]["cause"], json!(["missing"]));
        assert_eq!(value["diagnostics"][1]["hints"], json!(["inspect"]));
        let restored: DiagnosticEnvelope<serde_json::Value> =
            serde_json::from_value(value).unwrap();
        assert_eq!(restored, envelope);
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
        let envelope = DiagnosticEnvelope::new(json!({"ok": true}), Vec::new());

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
