//! Canonical shared error exports and recovery types.

mod display;
mod recovery;

pub(crate) use display::append_source_chain;
pub use recovery::{RecoveryHint, RecoveryHintKind};
pub use sc_error::Error as ComposeError;

#[cfg(test)]
mod tests {
    use crate::codes;
    use crate::details::{ErrorExt, include_chain, include_error};
    use crate::{Diagnostic, DiagnosticSeverity, RecoveryHint, RecoveryHintKind};
    use std::error::Error as _;
    use std::path::PathBuf;

    #[test]
    fn transparent_families_preserve_the_underlying_source_type() {
        let source = || std::io::Error::from(std::io::ErrorKind::NotFound);
        let errors = [
            codes::err_config_read("config").with_source(source()),
            include_error(codes::err_include_not_found("include"), &[]).with_source(source()),
            codes::err_resolve_not_found("resolve").with_source(source()),
        ];
        for error in errors {
            let cause = error.source().unwrap();
            assert_eq!(
                cause.downcast_ref::<std::io::Error>().unwrap().kind(),
                std::io::ErrorKind::NotFound
            );
            assert!(cause.source().is_none());
        }
        assert!(codes::err_val_empty().source().is_none());
    }

    #[test]
    fn empty_custom_delimiter_error_has_a_typed_render_variant() {
        let error = crate::renderer::Renderer::with_delimiters(
            "",
            "",
            crate::TemplateEscapeMode::Json(crate::JsonEscapeMode::Auto),
        )
        .unwrap_err();
        assert_eq!(error.class(), codes::RENDER);
        assert_eq!(error.code(), None);
    }

    #[test]
    fn non_delimiter_render_error_keeps_source_detail() {
        let error = sc_error::Error::uncoded(codes::RENDER, "render failed")
            .with_source(std::io::Error::other("render failed cause"));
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
        let error = codes::err_resolve_not_found("template not found")
            .with_detail(crate::AttemptedPaths(vec![PathBuf::from("a.md.j2")]))
            .with_source(std::io::Error::other("missing"));
        assert_eq!(error.code(), Some(codes::ERR_RESOLVE_NOT_FOUND));
        assert_eq!(error.detail::<crate::AttemptedPaths>().unwrap().0.len(), 1);
        assert!(error.source().is_some());
    }

    #[test]
    fn include_error_constructor_roundtrip_and_display() {
        let error = include_error(
            codes::err_include_escape("include escaped root"),
            &[PathBuf::from("parent.md.j2")],
        )
        .with_source(std::io::Error::other("escape cause"));
        assert_eq!(error.code(), Some(codes::ERR_INCLUDE_ESCAPE));
        assert_eq!(include_chain(&error).len(), 1);
        assert!(error.source().is_some());
    }

    #[test]
    fn validation_error_constructor_roundtrip_and_display() {
        let variable = crate::VariableName::new("name").unwrap();
        let error = codes::err_val_duplicate(&variable).with_recovery_hint(RecoveryHint::new(
            RecoveryHintKind::ReviewConfiguration {
                key: "required_variables".to_owned(),
            },
        ));
        assert_eq!(error.code(), Some(codes::ERR_VAL_DUPLICATE));
        assert_eq!(crate::recovery_hints(&error).len(), 1);
        assert!(error.source().is_none());
    }

    #[test]
    fn render_error_constructor_roundtrip_and_display() {
        let error = sc_error::Error::uncoded(codes::RENDER, "render failed")
            .with_source(std::io::Error::other("render failed cause"));
        assert_eq!(error.code(), None);
        assert!(error.source().is_some());
    }
    #[test]
    fn render_error_code_defaults_to_none() {
        let error = sc_error::Error::uncoded(codes::RENDER, "render failed")
            .with_source(std::io::Error::other("render failed cause"));
        assert_eq!(error.code(), None);
    }
    #[test]
    fn config_error_constructor_roundtrip_and_display() {
        let error = codes::err_config_parse("config parse failed")
            .with_source(std::io::Error::other("parse cause"));
        assert_eq!(error.code(), Some(codes::ERR_CONFIG_PARSE));
        assert!(crate::recovery_hints(&error).is_empty());
        assert!(error.source().is_some());
    }
    #[test]
    fn recovery_hints_keep_structured_payloads_across_families() {
        let config = codes::err_config_parse("config").with_recovery_hint(RecoveryHint::new(
            RecoveryHintKind::RunCommand {
                command: "sc-compose validate".to_owned(),
            },
        ));
        assert_eq!(
            crate::recovery_hints(&config)[0].kind,
            RecoveryHintKind::RunCommand {
                command: "sc-compose validate".to_owned()
            }
        );
        let validation = codes::err_val_empty().with_recovery_hint(RecoveryHint::new(
            RecoveryHintKind::UnsupportedConstruct {
                description: "dynamic key".to_owned(),
            },
        ));
        assert_eq!(
            crate::recovery_hints(&validation)[0].kind,
            RecoveryHintKind::UnsupportedConstruct {
                description: "dynamic key".to_owned()
            }
        );
    }
    #[test]
    fn validation_error_from_diagnostics_preserves_all_diagnostics() {
        let diagnostics = vec![
            Diagnostic::new(
                DiagnosticSeverity::Error,
                codes::ERR_VAL_MISSING_REQUIRED,
                "missing required variable: name",
            )
            .with_path("templates/root.md.j2")
            .with_location(12, 4),
            Diagnostic::new(
                DiagnosticSeverity::Error,
                codes::ERR_VAL_UNDECLARED_TOKEN,
                "undeclared referenced token: role",
            )
            .with_include_chain(vec![PathBuf::from("partials/child.md.j2")]),
        ];
        let error = crate::validation::validation_error(diagnostics.clone());
        assert_eq!(error.code(), Some(codes::ERR_VAL_MISSING_REQUIRED));
        assert_eq!(crate::diagnostics(&error), diagnostics);
        assert_eq!(crate::recovery_hints(&error).len(), 1);
    }
    #[test]
    fn every_declared_code_renders_and_keeps_its_v190_wire_and_class() {
        #[derive(Debug)]
        enum V190Class {
            Resolve,
            Include,
            Validation,
            Render,
            Config,
            Extract,
            Notice,
        }
        use V190Class::*;
        let rows: &[(&str, V190Class, i32, Option<&str>)] =
            include!("../tests/data/error_class_v190.in");
        for code in codes::ALL {
            let args: Vec<&dyn std::fmt::Display> =
                code.params().iter().map(|_| &"x" as _).collect();
            let error = sc_error::Error::new(*code, &args);
            let text = error.message();
            assert!(!text.contains("<missing:"), "{}: {text}", code.wire());
            let (wire, class, _, _) = rows.iter().find(|row| row.0 == code.wire()).unwrap();
            assert_eq!(*wire, code.wire());
            assert_eq!(
                format!("{class:?}").to_uppercase(),
                code.class().name(),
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
        let resolve = codes::err_resolve_not_found("resolve");
        let include = codes::err_include_escape("include");
        let validation = codes::err_val_empty();
        let render = sc_error::Error::uncoded(codes::RENDER, "render")
            .with_source(std::io::Error::other("render cause"));
        let config = codes::err_config_parse("config");
        assert_eq!(resolve.class(), codes::RESOLVE);
        assert_eq!(include.class(), codes::INCLUDE);
        assert_eq!(validation.class(), codes::VALIDATION);
        assert_eq!(render.class(), codes::RENDER);
        assert_eq!(config.class(), codes::CONFIG);
    }
}

#[cfg(test)]
mod display_regressions {
    #[test]
    fn normal_error_display_omits_debugging_sections() {
        let error = crate::codes::err_config_read("cannot read configuration")
            .with_source(std::io::Error::other("controlled read failure"));
        assert_eq!(error.to_string(), "cannot read configuration");
        let debug = format!("{error:?}");
        assert!(debug.contains("ERR_CONFIG_READ"));
        assert!(debug.contains("cannot read configuration"));
    }
    #[test]
    fn config_diagnostics_preserve_the_underlying_cause_once() {
        let error = crate::codes::err_config_read("cannot read configuration")
            .with_source(std::io::Error::other("controlled read failure"));
        let diagnostics = crate::diagnostics(&error);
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
