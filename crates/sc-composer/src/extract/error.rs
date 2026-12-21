//! Error types for the known-template extraction contract.

use std::error::Error;

use super::{ExtractionDiagnostic, ExtractionDiagnosticKind};

impl sc_error::Detail for ExtractionDiagnostic {
    fn field(&self) -> (&'static str, sc_error::Field) {
        use sc_error::Field;
        let kind = match self.kind {
            ExtractionDiagnosticKind::Unsupported => "unsupported",
            ExtractionDiagnosticKind::Ambiguous => "ambiguous",
            ExtractionDiagnosticKind::NotObserved => "not_observed",
            ExtractionDiagnosticKind::Malformed => "malformed",
        };
        (
            "extraction",
            Field::Object(vec![
                ("code".into(), self.code.wire().into()),
                ("kind".into(), kind.into()),
                ("message".into(), self.message.clone().into()),
                (
                    "occurrence".into(),
                    self.occurrence.map(|index| index.0).into(),
                ),
            ]),
        )
    }
}

pub(crate) fn invalid_request(
    name: &str,
    expected: impl std::fmt::Display,
    given: impl std::fmt::Display,
) -> crate::ComposeError {
    sc_error::Error::argument(name, expected, given)
}

pub(crate) fn unsupported(message: impl Into<String>) -> crate::ComposeError {
    format_error(
        crate::codes::ERR_EXTRACT_UNSUPPORTED,
        ExtractionDiagnosticKind::Unsupported,
        message,
        None,
    )
}

pub(crate) fn malformed(message: impl Into<String>) -> crate::ComposeError {
    format_error(
        crate::codes::ERR_EXTRACT_MALFORMED,
        ExtractionDiagnosticKind::Malformed,
        message,
        None,
    )
}

fn format_error(
    code: sc_error::Code,
    kind: ExtractionDiagnosticKind,
    message: impl Into<String>,
    occurrence: Option<super::OccurrenceIndex>,
) -> crate::ComposeError {
    let message = message.into();
    sc_error::Error::from_code(code, &message)
        .with_message(&message)
        .with_detail(ExtractionDiagnostic::new(code, kind, &message, occurrence))
}

pub(crate) fn ambiguous(
    message: impl Into<String>,
    occurrence: Option<super::OccurrenceIndex>,
) -> crate::ComposeError {
    format_error(
        crate::codes::ERR_EXTRACT_AMBIGUOUS,
        ExtractionDiagnosticKind::Ambiguous,
        message,
        occurrence,
    )
}

#[derive(Clone, Copy)]
pub(super) enum DecodeFailure {
    Depth,
    Duplicate,
}

// Format data stays separate from the constructors so codes do not require a new constructor
// implementation for every extraction format.
pub(super) struct ErrorSpec {
    pub(super) code: sc_error::Code,
    kind: ExtractionDiagnosticKind,
}

impl ErrorSpec {
    pub(super) fn error(&self, message: impl Into<String>) -> crate::ComposeError {
        format_error(self.code, self.kind, message, None)
    }

    pub(super) fn with_source(
        &self,
        message: impl Into<String>,
        source: impl Error + Send + Sync + 'static,
    ) -> crate::ComposeError {
        self.error(message).with_source(source)
    }
}

pub(super) struct FormatErrors {
    pub(super) template: ErrorSpec,
    pub(super) malformed: ErrorSpec,
    pub(super) duplicate: ErrorSpec,
    pub(super) value: ErrorSpec,
    shape: ErrorSpec,
    missing_path: ErrorSpec,
    pub(super) ambiguity: ErrorSpec,
    pub(super) input_limit: ErrorSpec,
    pub(super) name: &'static str,
    pub(super) missing_key_kind: &'static str,
}

impl FormatErrors {
    pub(super) fn shape(&self, path: &str, message: impl Into<String>) -> crate::ComposeError {
        self.shape.error(format!("{} at {path}", message.into()))
    }

    pub(super) fn missing_path(&self, path: &str, key: &str) -> crate::ComposeError {
        self.missing_path.error(sc_error::fill(
            self.missing_path.code.message(),
            &[&self.name, &path, &self.missing_key_kind, &key],
        ))
    }

    pub(super) fn map_raw_text(
        &self,
        error: super::raw_text::RawTextMatchError,
        path: &str,
    ) -> crate::ComposeError {
        map_raw_text(error, &self.template, &self.shape, Some(path))
    }
}

pub(super) fn map_raw_text(
    error: super::raw_text::RawTextMatchError,
    template: &ErrorSpec,
    shape: &ErrorSpec,
    path: Option<&str>,
) -> crate::ComposeError {
    use super::raw_text::{RawTextMatchError, format_diagnostic_message};
    match error {
        RawTextMatchError::InvalidTemplate { span, message } => {
            template.error(format_diagnostic_message(&message, span))
        }
        RawTextMatchError::StaticMismatch { span, message } => {
            let message = format_diagnostic_message(&message, span);
            shape.error(match path {
                Some(path) => format!("{message} at {path}"),
                None => message,
            })
        }
        RawTextMatchError::AmbiguousDelimiter { span, message } => {
            let message = format_diagnostic_message(&message, span);
            ambiguous(message, None)
        }
    }
}

pub(super) struct XmlErrors {
    pub(super) template: ErrorSpec,
    pub(super) shape: ErrorSpec,
    pub(super) input_limit: ErrorSpec,
    pub(super) element: ErrorSpec,
    pub(super) attribute: ErrorSpec,
    pub(super) child: ErrorSpec,
}

mod rows;
pub(in crate::extract) use rows::{
    JSON, RAW_PARSE, RAW_SHAPE, RAW_TEMPLATE, TOML, XML, XML_CONTROL, XML_DELIMITERS, XML_DYNAMIC,
    XML_NAMESPACES, YAML, YAML_ALIAS, YAML_STREAM,
};

#[cfg(test)]
mod tests {
    #[test]
    fn shared_raw_mapping_preserves_raw_and_xml_contracts() {
        use super::super::raw_text::RawTextMatchError;
        let raw = super::map_raw_text(
            RawTextMatchError::StaticMismatch {
                span: None,
                message: "different".into(),
            },
            &super::RAW_TEMPLATE,
            &super::RAW_SHAPE,
            None,
        );
        assert_eq!(raw.message(), "different");
        assert_eq!(raw.code(), crate::codes::ERR_EXTRACT_RAW_STATIC_MISMATCH);
        let xml = super::map_raw_text(
            RawTextMatchError::AmbiguousDelimiter {
                span: None,
                message: "ambiguous".into(),
            },
            &super::XML.template,
            &super::XML.shape,
            Some("$.item[0]"),
        );
        assert_eq!(xml.code(), crate::codes::ERR_EXTRACT_AMBIGUOUS);
    }
    #[test]
    fn adapter_messages_keep_codes_out_of_display() {
        let errors = [
            crate::extract::error::invalid_request("request", "valid request", "invalid"),
            crate::extract::error::unsupported("unsupported"),
            crate::extract::error::malformed("malformed"),
            super::ambiguous("ambiguous", None),
        ];
        for (error, expected) in errors.iter().zip([
            "argument `request` must be valid request; got invalid",
            "unsupported",
            "malformed",
            "ambiguous",
        ]) {
            assert_eq!(error.message(), expected);
        }
    }
}
