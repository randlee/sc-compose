//! Canonical crate-owned error families.

use crate::diagnostics::{DiagnosticCode, ErrorClass};

mod config;
mod core;
mod diagnostics;
mod display;
pub(crate) use display::append_source_chain;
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

    /// Return the failing family's human-readable message.
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::Resolve(error) => error.message(),
            Self::Include(error) => error.message(),
            Self::Validation(error) => error.message(),
            Self::Render(error) => error.message(),
            Self::Config(error) => error.message(),
        }
    }

    /// Return the recovery hints of families that carry them.
    #[must_use]
    pub fn recovery_hints(&self) -> &[RecoveryHint] {
        match self {
            Self::Validation(error) => error.recovery_hints(),
            Self::Config(error) => error.recovery_hints(),
            Self::Resolve(_) | Self::Include(_) | Self::Render(_) => &[],
        }
    }

    /// Return the class of the failing family. It equals `code().class()`
    /// except for codes some families reuse (for example `ERR_CONFIG_READ`
    /// raised by include expansion keeps the include class).
    #[must_use]
    pub const fn class(&self) -> ErrorClass {
        match self {
            Self::Resolve(_) => ErrorClass::Resolve,
            Self::Include(_) => ErrorClass::Include,
            Self::Validation(_) => ErrorClass::Validation,
            Self::Render(_) => ErrorClass::Render,
            Self::Config(_) => ErrorClass::Config,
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
    fn transparent_families_preserve_the_underlying_source_type() {
        let source = || std::io::Error::from(std::io::ErrorKind::NotFound);
        let errors = [
            ComposeError::from(
                ConfigError::new(DiagnosticCode::ErrConfigRead, "config").with_source(source()),
            ),
            ComposeError::from(
                IncludeError::new(DiagnosticCode::ErrIncludeNotFound, "include", Vec::new())
                    .with_source(source()),
            ),
            ComposeError::from(
                ResolveError::new(DiagnosticCode::ErrResolveNotFound, "resolve", Vec::new())
                    .with_source(source()),
            ),
        ];
        for error in errors {
            let cause = error.source().unwrap();
            assert_eq!(
                cause.downcast_ref::<std::io::Error>().unwrap().kind(),
                std::io::ErrorKind::NotFound
            );
            assert!(cause.source().is_none());
        }
        let validation = ComposeError::from(ValidationError::new(
            DiagnosticCode::ErrValEmpty,
            "validation",
        ));
        assert!(validation.source().is_none());
    }

    #[test]
    fn empty_custom_delimiter_error_has_a_typed_render_variant() {
        let error = ComposeError::from(Renderer::with_delimiters("", "").unwrap_err());
        assert!(matches!(error, ComposeError::Render(_)));
        assert_eq!(error.code(), None);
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
        assert!(error.source().is_some());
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
        assert!(error.source().is_some());
    }

    #[test]
    fn validation_error_constructor_roundtrip_and_display() {
        let variable = VariableName::new("name").unwrap();
        let error = ValidationError::duplicate_variable(&variable);

        assert_eq!(error.code(), DiagnosticCode::ErrValDuplicate);
        assert_eq!(error.recovery_hints().len(), 1);
        assert!(error.source().is_none());
    }

    #[test]
    fn render_error_constructor_roundtrip_and_display() {
        let error = RenderError::render(std::io::Error::other("render failed"));
        assert_eq!(error.code(), None);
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
        assert_eq!(error.recovery_hints().len(), 1);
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
mod display_regressions {
    use super::{ComposeError, ConfigError};
    use crate::DiagnosticCode;

    #[test]
    fn normal_error_display_omits_debugging_sections() {
        let error = ConfigError::new(DiagnosticCode::ErrConfigRead, "cannot read configuration")
            .with_source(std::io::Error::other("controlled read failure"));
        assert_eq!(error.to_string(), "cannot read configuration");
        assert!(format!("{error:?}").contains("backtrace"));
    }

    #[test]
    fn config_diagnostics_preserve_the_underlying_cause_once() {
        let error = ComposeError::from(
            ConfigError::new(DiagnosticCode::ErrConfigRead, "cannot read configuration")
                .with_source(std::io::Error::other("controlled read failure")),
        );
        let diagnostics = error.diagnostics();
        assert_eq!(
            diagnostics[0]
                .message
                .matches("controlled read failure")
                .count(),
            1
        );
        assert!(diagnostics[0].message.contains("cannot read configuration"));
    }
}
