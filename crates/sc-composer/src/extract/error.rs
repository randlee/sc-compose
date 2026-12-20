//! Error types for the known-template extraction contract.

use crate::messages::PATH_IS_MISSING;
use std::error::Error;

use crate::error::{RecoveryHint, RecoveryHintKind};

use super::{ExtractionDiagnostic, ExtractionDiagnosticKind};

pub(crate) fn invalid_request(message: impl Into<String>) -> crate::ComposeError {
    crate::codes::err_extract_invalid_request(message.into()).with_detail(crate::RecoveryHints(
        vec![review_configuration(
            "extraction request sources and filters",
        )],
    ))
}

pub(crate) fn unsupported(
    message: impl Into<String>,
    recovery: RecoveryHintKind,
) -> crate::ComposeError {
    format_error(
        crate::codes::ERR_EXTRACT_UNSUPPORTED,
        ExtractionDiagnosticKind::Unsupported,
        message,
        None,
        recovery,
    )
}

pub(crate) fn malformed(
    message: impl Into<String>,
    recovery: RecoveryHintKind,
) -> crate::ComposeError {
    format_error(
        crate::codes::ERR_EXTRACT_MALFORMED,
        ExtractionDiagnosticKind::Malformed,
        message,
        None,
        recovery,
    )
}

fn format_error(
    code: sc_error::Code,
    kind: ExtractionDiagnosticKind,
    message: impl Into<String>,
    occurrence: Option<super::OccurrenceIndex>,
    recovery: RecoveryHintKind,
) -> crate::ComposeError {
    let message = message.into();
    sc_error::Error::from_code(code, &message)
        .with_message(&message)
        .with_detail(ExtractionDiagnostic::new(code, kind, &message, occurrence))
        .with_detail(crate::RecoveryHints(vec![RecoveryHint::new(recovery)]))
}

pub(crate) fn ambiguous_delimiter(message: impl Into<String>) -> crate::ComposeError {
    ambiguous(
        message,
        None,
        RecoveryHintKind::DisambiguateOccurrences {
            description: "add static text between adjacent variable expressions".to_owned(),
        },
    )
}

pub(crate) fn ambiguous(
    message: impl Into<String>,
    occurrence: Option<super::OccurrenceIndex>,
    recovery: RecoveryHintKind,
) -> crate::ComposeError {
    format_error(
        crate::codes::ERR_EXTRACT_AMBIGUOUS,
        ExtractionDiagnosticKind::Ambiguous,
        message,
        occurrence,
        recovery,
    )
}

fn review_configuration(key: &str) -> RecoveryHint {
    RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
        key: key.to_owned(),
    })
}

#[derive(Clone, Copy)]
pub(super) enum DecodeFailure {
    Depth,
    Duplicate,
}

// Format data stays separate from the constructors so codes and recovery text
// do not require a new constructor implementation for every extraction format.
enum Recovery {
    UnsupportedConstruct,
    InspectInput,
    DisambiguateOccurrences,
}

pub(super) struct ErrorSpec {
    pub(super) code: sc_error::Code,
    kind: ExtractionDiagnosticKind,
    recovery: Recovery,
    description: &'static str,
}

impl ErrorSpec {
    fn recovery_hint(&self) -> RecoveryHintKind {
        let description = self.description.to_owned();
        match self.recovery {
            Recovery::UnsupportedConstruct => {
                RecoveryHintKind::UnsupportedConstruct { description }
            }
            Recovery::InspectInput => RecoveryHintKind::InspectInput { description },
            Recovery::DisambiguateOccurrences => {
                RecoveryHintKind::DisambiguateOccurrences { description }
            }
        }
    }

    pub(super) fn error(&self, message: impl Into<String>) -> crate::ComposeError {
        format_error(self.code, self.kind, message, None, self.recovery_hint())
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
            PATH_IS_MISSING,
            &[&self.name, &path, &self.missing_key_kind, &key],
        ))
    }

    pub(super) fn map_raw_text(
        &self,
        error: super::raw_text::RawTextMatchError,
        path: &str,
    ) -> crate::ComposeError {
        map_raw_text(error, &self.template, &self.shape, Some(path), None)
    }
}

pub(super) fn map_raw_text(
    error: super::raw_text::RawTextMatchError,
    template: &ErrorSpec,
    shape: &ErrorSpec,
    path: Option<&str>,
    ambiguity_hint: Option<&str>,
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
            if let Some(description) = ambiguity_hint {
                ambiguous(
                    message,
                    None,
                    RecoveryHintKind::DisambiguateOccurrences {
                        description: description.to_owned(),
                    },
                )
            } else {
                ambiguous_delimiter(message)
            }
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
    use super::{RecoveryHintKind, ambiguous};
    use std::error::Error as _;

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
            None,
        );
        assert_eq!(raw.message(), "different");
        assert_eq!(
            raw.code(),
            Some(crate::codes::ERR_EXTRACT_RAW_STATIC_MISMATCH)
        );
        let xml = super::map_raw_text(
            RawTextMatchError::AmbiguousDelimiter {
                span: None,
                message: "ambiguous".into(),
            },
            &super::XML.template,
            &super::XML.shape,
            Some("$.item[0]"),
            Some("select one XML occurrence path or rename the repeated variable"),
        );
        assert_eq!(xml.code(), Some(crate::codes::ERR_EXTRACT_AMBIGUOUS));
        assert_eq!(
            crate::recovery_hints(&xml)[0].kind,
            RecoveryHintKind::DisambiguateOccurrences {
                description: "select one XML occurrence path or rename the repeated variable"
                    .into(),
            }
        );
    }

    #[test]
    fn adapter_message_keeps_native_wording_without_code_prefix() {
        let hint = RecoveryHintKind::InspectInput {
            description: "input".into(),
        };
        let errors = [
            crate::extract::error::invalid_request("invalid"),
            crate::extract::error::unsupported("unsupported", hint.clone()),
            crate::extract::error::malformed("malformed", hint.clone()),
            ambiguous("ambiguous", None, hint),
        ];
        for (error, expected) in
            errors
                .iter()
                .zip(["invalid", "unsupported", "malformed", "ambiguous"])
        {
            assert_eq!(error.message(), expected);
        }
    }

    #[test]
    fn extract_error_hints_are_supplied_by_caller() {
        let hint = RecoveryHintKind::InspectInput {
            description: "inspect the caller's custom format".to_owned(),
        };
        let errors = [
            crate::extract::error::unsupported("unsupported", hint.clone()),
            crate::extract::error::malformed("malformed", hint.clone()),
            ambiguous("ambiguous", None, hint.clone()),
            crate::extract::error::unsupported("unsupported source", hint.clone())
                .with_source(std::io::Error::other("cause")),
            crate::extract::error::malformed("malformed source", hint.clone())
                .with_source(std::io::Error::other("cause")),
        ];
        for (error, (message, code)) in errors.iter().zip([
            ("unsupported", "ERR_EXTRACT_UNSUPPORTED"),
            ("malformed", "ERR_EXTRACT_MALFORMED"),
            ("ambiguous", "ERR_EXTRACT_AMBIGUOUS"),
            ("unsupported source", "ERR_EXTRACT_UNSUPPORTED"),
            ("malformed source", "ERR_EXTRACT_MALFORMED"),
        ]) {
            assert_eq!(crate::recovery_hints(error).len(), 1);
            assert_eq!(crate::recovery_hints(error)[0].kind, hint);
            assert_eq!(error.to_string(), message);
            assert_eq!(error.code().unwrap().wire(), code);
        }
        for error in &errors[3..] {
            assert_eq!(error.source().unwrap().to_string(), "cause");
        }
    }
}
