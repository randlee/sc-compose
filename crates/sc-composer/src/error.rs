//! Canonical crate-owned error families.

use crate::diagnostics::{DiagnosticCode, ErrorClass};

mod config;
mod core;
mod diagnostics;
mod display;
pub(crate) use display::append_source_chain;
pub use display::fill;
mod include;
mod recovery;
mod render;
mod resolve;
mod validation;

pub use config::ConfigError;
pub use include::include_chain;
pub(crate) use include::{diagnostic_code, error_class, include_error};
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
    Include(#[from] sc_error::Error),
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
    pub fn code(&self) -> Option<DiagnosticCode> {
        match self {
            Self::Resolve(error) => Some(error.code()),
            Self::Include(error) => error.code().map(diagnostic_code),
            Self::Validation(error) => Some(error.code()),
            Self::Render(error) => error.code(),
            Self::Config(error) => Some(error.code()),
        }
    }

    /// Return the failing family's human-readable message.
    #[must_use]
    pub fn message(&self) -> std::borrow::Cow<'_, str> {
        self.family().1
    }

    /// Return the recovery hints of families that carry them.
    #[must_use]
    pub fn recovery_hints(&self) -> &[RecoveryHint] {
        self.family().2
    }

    /// Return the class of the failing family. It equals `code().class()`
    /// except for codes some families reuse (for example `ERR_CONFIG_READ`
    /// raised by include expansion keeps the include class).
    #[must_use]
    pub fn class(&self) -> ErrorClass {
        self.family().0
    }

    fn family(&self) -> (ErrorClass, std::borrow::Cow<'_, str>, &[RecoveryHint]) {
        match self {
            Self::Resolve(e) => (ErrorClass::Resolve, e.message().into(), &[]),
            Self::Include(e) => (error_class(e.class()), e.message().into(), &[]),
            Self::Validation(e) => (
                ErrorClass::Validation,
                e.message().into(),
                e.recovery_hints(),
            ),
            Self::Render(e) => (ErrorClass::Render, e.message().into(), &[]),
            Self::Config(e) => (ErrorClass::Config, e.message().into(), e.recovery_hints()),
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
        ComposeError, ConfigError, RecoveryHint, RecoveryHintKind, RenderError, ResolveError,
        ValidationError, include_chain, include_error,
    };
    use crate::Diagnostic;
    use crate::codes;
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
                include_error(codes::err_include_not_found("include"), &[]).with_source(source()),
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
        let error = ComposeError::from(
            Renderer::with_delimiters(
                "",
                "",
                crate::TemplateEscapeMode::Json(crate::JsonEscapeMode::Auto),
            )
            .unwrap_err(),
        );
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
        let error = include_error(
            codes::err_include_escape("include escaped root"),
            &[std::path::PathBuf::from("parent.md.j2")],
        )
        .with_source(std::io::Error::other("escape"));

        assert_eq!(error.code(), Some(codes::ERR_INCLUDE_ESCAPE));
        assert_eq!(include_chain(&error).len(), 1);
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
    fn every_declared_code_renders_and_keeps_its_v190_wire_and_class() {
        for code in codes::ALL {
            let args: Vec<&dyn std::fmt::Display> =
                code.params().iter().map(|_| &"x" as _).collect();
            let error = sc_error::Error::new(*code, &args);
            let text = error.message();
            assert!(!text.contains("<missing:"), "{}: {text}", code.wire());
            let legacy = super::diagnostic_code(*code);
            assert_eq!(legacy.as_str(), code.wire());
            assert_eq!(
                super::error_class(code.class()),
                legacy.class(),
                "{}",
                code.wire()
            );
        }
    }

    #[test]
    fn single_message_rows_keep_their_v190_wording() {
        assert_eq!(
            codes::err_include_cycle("<path>").message(),
            "include cycle detected at <path>"
        );
        assert_eq!(
            codes::err_include_depth("<max_depth>").message(),
            "include depth exceeded maximum of <max_depth>"
        );
    }

    #[test]
    fn compose_error_from_conversions_cover_all_variants() {
        let resolve = ComposeError::from(ResolveError::new(
            DiagnosticCode::ErrResolveNotFound,
            "resolve",
            Vec::new(),
        ));
        let include = ComposeError::from(codes::err_include_escape("include"));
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
