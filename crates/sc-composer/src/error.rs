//! Canonical crate-owned error families.

use crate::diagnostics::DiagnosticCode;

mod common;
mod config;
mod display;
mod include;
mod recovery;
mod render;
mod resolve;
mod validation;

pub use config::ConfigError;
pub use include::IncludeError;
pub use recovery::{RecoveryHint, RecoveryHintKind};
pub use render::RenderError;
pub use resolve::ResolveError;
pub use validation::ValidationError;

/// Top-level failure returned from compose, validate, and helper entry points.
#[derive(Debug, thiserror::Error)]
pub enum ComposeError {
    /// Profile or file resolution failed.
    #[error(transparent)]
    Resolve(#[from] ResolveError),
    /// Include expansion failed.
    #[error(transparent)]
    Include(#[from] IncludeError),
    /// Validation failed.
    #[error(transparent)]
    Validation(Box<ValidationError>),
    /// Rendering failed.
    #[error(transparent)]
    Render(#[from] RenderError),
    /// Configuration or parsing failed.
    #[error(transparent)]
    Config(#[from] ConfigError),
}

impl ComposeError {
    /// Return the stable diagnostic code when one is available.
    #[must_use]
    pub const fn code(&self) -> Option<DiagnosticCode> {
        match self {
            Self::Resolve(error) => Some(error.code()),
            Self::Include(error) => Some(error.code()),
            Self::Validation(error) => Some(error.code()),
            Self::Render(error) => error.code(),
            Self::Config(error) => Some(error.code()),
        }
    }
}

impl From<ValidationError> for ComposeError {
    fn from(value: ValidationError) -> Self {
        Self::Validation(Box::new(value))
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;
    use std::path::PathBuf;

    use super::{
        ComposeError, ConfigError, IncludeError, RecoveryHint, RecoveryHintKind, RenderError,
        ResolveError, ValidationError,
    };
    use crate::Diagnostic;
    use crate::diagnostics::{DiagnosticCode, DiagnosticSeverity};
    use crate::renderer::Renderer;
    use crate::types::VariableName;

    #[test]
    fn empty_custom_delimiter_error_does_not_duplicate_source_text() {
        let error = ComposeError::from(Renderer::with_delimiters("", "").unwrap_err());
        let mut formatted = error.to_string();
        if let Some(source) = error.source() {
            formatted.push_str(": ");
            formatted.push_str(&source.to_string());
        }

        assert_eq!(formatted.matches("invalid custom delimiters").count(), 1);
    }

    #[test]
    fn non_delimiter_render_error_keeps_source_detail() {
        let error = ComposeError::from(RenderError::render(std::io::Error::other("render failed")));
        let mut formatted = error.to_string();
        if let Some(source) = error.source() {
            formatted.push_str(": ");
            formatted.push_str(&source.to_string());
        }

        assert!(!formatted.is_empty());
        assert!(formatted.contains("render failed"));
    }

    #[test]
    fn resolve_error_constructor_roundtrip_and_display() {
        let error = ResolveError::new(
            DiagnosticCode::ErrResolveNotFound,
            "template not found",
            vec![std::path::PathBuf::from("a.md.j2")],
        )
        .with_source(std::io::Error::other("missing"));

        assert_eq!(error.code(), DiagnosticCode::ErrResolveNotFound);
        assert_eq!(error.attempted_paths().len(), 1);
        assert!(error.to_string().contains("template not found"));
        assert!(error.to_string().contains("caused by:"));
        assert!(error.to_string().contains("missing"));
        assert!(!error.to_string().contains("\nbacktrace:"));
        assert!(error.source().is_some());
    }

    #[test]
    fn include_error_constructor_roundtrip_and_display() {
        let error = IncludeError::new(
            DiagnosticCode::ErrIncludeEscape,
            "include escaped root",
            vec![std::path::PathBuf::from("parent.md.j2")],
        )
        .with_source(std::io::Error::other("escape"));

        assert_eq!(error.code(), DiagnosticCode::ErrIncludeEscape);
        assert_eq!(error.include_chain().len(), 1);
        assert!(error.to_string().contains("include escaped root"));
        assert!(error.to_string().contains("caused by:"));
        assert!(error.to_string().contains("escape"));
        assert!(!error.to_string().contains("\nbacktrace:"));
        assert!(error.source().is_some());
    }

    #[test]
    fn validation_error_constructor_roundtrip_and_display() {
        let variable = VariableName::new("name").unwrap();
        let error = ValidationError::duplicate_variable(&variable);

        assert_eq!(error.code(), DiagnosticCode::ErrValDuplicate);
        assert_eq!(error.recovery_hints().len(), 1);
        assert!(error.to_string().contains("duplicate frontmatter variable"));
        assert!(!error.to_string().contains("\nbacktrace:"));
        assert!(error.source().is_none());
    }

    #[test]
    fn render_error_constructor_roundtrip_and_display() {
        let error = RenderError::render(std::io::Error::other("render failed"));
        assert_eq!(error.code(), None);
        assert!(error.to_string().contains("template rendering failed"));
        assert!(error.source().is_some());
    }

    #[test]
    fn render_error_code_defaults_to_none() {
        let error = RenderError::render(std::io::Error::other("render failed"));
        assert_eq!(error.code(), None);
    }

    #[test]
    fn config_error_constructor_roundtrip_and_display() {
        let error = ConfigError::new(DiagnosticCode::ErrConfigParse, "config parse failed")
            .with_source(std::io::Error::other("parse"));

        assert_eq!(error.code(), DiagnosticCode::ErrConfigParse);
        assert!(error.recovery_hints().is_empty());
        assert!(error.to_string().contains("config parse failed"));
        assert!(error.to_string().contains("caused by:"));
        assert!(error.to_string().contains("parse"));
        assert!(!error.to_string().contains("\nbacktrace:"));
        assert!(error.source().is_some());
    }

    #[test]
    fn recovery_hints_keep_structured_payloads_across_families() {
        let config = ConfigError::new(DiagnosticCode::ErrConfigParse, "config").with_recovery_hint(
            RecoveryHint::new(RecoveryHintKind::RunCommand {
                command: "sc-compose validate".to_owned(),
            }),
        );
        assert_eq!(
            config.recovery_hints()[0].kind,
            RecoveryHintKind::RunCommand {
                command: "sc-compose validate".to_owned(),
            }
        );

        let validation = ValidationError::new(DiagnosticCode::ErrValEmpty, "validation")
            .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::UnsupportedConstruct {
                description: "dynamic key".to_owned(),
            }));
        assert_eq!(
            validation.recovery_hints()[0].kind,
            RecoveryHintKind::UnsupportedConstruct {
                description: "dynamic key".to_owned(),
            }
        );
    }

    #[test]
    fn validation_error_from_diagnostics_preserves_all_diagnostics() {
        let diagnostics = vec![
            Diagnostic::new(
                DiagnosticSeverity::Error,
                DiagnosticCode::ErrValMissingRequired,
                "missing required variable: name",
            )
            .with_path("templates/root.md.j2")
            .with_location(12, 4),
            Diagnostic::new(
                DiagnosticSeverity::Error,
                DiagnosticCode::ErrValUndeclaredToken,
                "undeclared referenced token: role",
            )
            .with_include_chain(vec![PathBuf::from("partials/child.md.j2")]),
        ];

        let error = ValidationError::from_diagnostics(diagnostics.clone());

        assert_eq!(error.code(), DiagnosticCode::ErrValMissingRequired);
        assert_eq!(error.diagnostics(), diagnostics.as_slice());
        assert!(error.to_string().contains("templates/root.md.j2:12:4"));
        assert!(
            error
                .to_string()
                .contains("include_chain=partials/child.md.j2")
        );
        assert_eq!(error.recovery_hints().len(), 1);
        assert!(!error.to_string().contains("\nbacktrace:"));
    }

    #[test]
    fn compose_error_from_conversions_cover_all_variants() {
        let resolve = ComposeError::from(ResolveError::new(
            DiagnosticCode::ErrResolveNotFound,
            "resolve",
            Vec::new(),
        ));
        let include = ComposeError::from(IncludeError::new(
            DiagnosticCode::ErrIncludeEscape,
            "include",
            Vec::new(),
        ));
        let validation = ComposeError::from(ValidationError::new(
            DiagnosticCode::ErrValEmpty,
            "validation",
        ));
        let render = ComposeError::from(RenderError::render(std::io::Error::other("render")));
        let config = ComposeError::from(ConfigError::new(DiagnosticCode::ErrConfigParse, "config"));

        assert!(matches!(resolve, ComposeError::Resolve(_)));
        assert!(matches!(include, ComposeError::Include(_)));
        assert!(matches!(validation, ComposeError::Validation(_)));
        assert!(matches!(render, ComposeError::Render(_)));
        assert!(matches!(config, ComposeError::Config(_)));
    }
}

#[cfg(test)]
mod source_contract_tests {
    use super::{ConfigError, IncludeError, ResolveError};
    use crate::DiagnosticCode;
    use std::error::Error;
    use std::io::{Error as IoError, ErrorKind};

    #[test]
    fn family_source_chains_preserve_original_typed_cause() {
        let errors: [Box<dyn Error>; 3] = [
            Box::new(
                ConfigError::new(DiagnosticCode::ErrConfigRead, "config")
                    .with_source(IoError::new(ErrorKind::PermissionDenied, "cause")),
            ),
            Box::new(
                IncludeError::new(
                    DiagnosticCode::ErrIncludePermissionDenied,
                    "include",
                    vec![],
                )
                .with_source(IoError::new(ErrorKind::PermissionDenied, "cause")),
            ),
            Box::new(
                ResolveError::new(DiagnosticCode::ErrResolveNotFound, "resolve", vec![])
                    .with_source(IoError::new(ErrorKind::PermissionDenied, "cause")),
            ),
        ];
        for error in errors {
            let source = error.source().unwrap();
            let io = source
                .downcast_ref::<IoError>()
                .expect("original typed source");
            assert_eq!(io.kind(), ErrorKind::PermissionDenied);
            assert_eq!(source.to_string(), "cause");
            assert!(source.source().is_none());
            assert_eq!(error.to_string().matches("caused by:").count(), 1);
        }
    }
}

#[cfg(test)]
mod compose_source_contract_tests {
    use super::{ComposeError, ConfigError, IncludeError, ResolveError};
    use crate::DiagnosticCode;
    use std::error::Error as _;
    use std::io::{Error, ErrorKind};

    #[test]
    fn compose_error_transparently_preserves_original_typed_source() {
        let errors = [
            ComposeError::from(
                ConfigError::new(DiagnosticCode::ErrConfigRead, "config")
                    .with_source(Error::new(ErrorKind::PermissionDenied, "cause")),
            ),
            ComposeError::from(
                IncludeError::new(
                    DiagnosticCode::ErrIncludePermissionDenied,
                    "include",
                    vec![],
                )
                .with_source(Error::new(ErrorKind::PermissionDenied, "cause")),
            ),
            ComposeError::from(
                ResolveError::new(DiagnosticCode::ErrResolveNotFound, "resolve", vec![])
                    .with_source(Error::new(ErrorKind::PermissionDenied, "cause")),
            ),
        ];
        for error in errors {
            let source = error.source().unwrap();
            assert_eq!(
                source.downcast_ref::<Error>().unwrap().kind(),
                ErrorKind::PermissionDenied
            );
            assert!(source.source().is_none());
            assert_eq!(error.to_string().matches("caused by:").count(), 1);
            assert_eq!(source.to_string(), "cause");
        }
    }
}
