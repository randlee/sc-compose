use std::fmt;

use anyhow::{Error, anyhow};
use sc_composer::{
    ComposeError, Diagnostic, DiagnosticCode, DiagnosticSeverity, RecoveryHint, RecoveryHintKind,
    WriteError,
};

#[derive(Debug)]
pub(crate) struct CommandError {
    pub(crate) exit_code: i32,
    pub(crate) diagnostic_code: Option<DiagnosticCode>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) recovery_hints: Vec<RecoveryHint>,
    pub(crate) error: Error,
    pub(crate) show_allowed_roots: bool,
}

impl CommandError {
    pub(crate) fn usage(error: Error) -> Self {
        Self {
            exit_code: crate::exit_codes::USAGE_FAIL,
            diagnostic_code: None,
            diagnostics: Vec::new(),
            recovery_hints: Vec::new(),
            error,
            show_allowed_roots: true,
        }
    }

    /// A failure with a stable code; the exit status comes from the code's class.
    pub(crate) fn coded(error: Error, code: DiagnosticCode) -> Self {
        Self::coded_with_hints(error, code, Vec::new())
    }

    pub(crate) fn coded_with_hints(
        error: Error,
        diagnostic_code: DiagnosticCode,
        recovery_hints: Vec<RecoveryHint>,
    ) -> Self {
        Self {
            exit_code: class_exit(diagnostic_code.class()),
            diagnostic_code: Some(diagnostic_code),
            diagnostics: vec![Diagnostic::new(
                DiagnosticSeverity::Error,
                diagnostic_code,
                format!("{error:#}"),
            )],
            recovery_hints,
            error,
            show_allowed_roots: true,
        }
    }

    pub(crate) fn compose(error: ComposeError) -> Self {
        let checked = std::error::Error::source(&error)
            .is_some_and(<dyn std::error::Error>::is::<sc_composer::OutputCheckError>);
        Self {
            exit_code: class_exit(error.class()),
            diagnostic_code: error.code(),
            diagnostics: error.diagnostics(),
            recovery_hints: if checked {
                Vec::new()
            } else {
                error.recovery_hints().to_vec()
            },
            error: anyhow!(error),
            show_allowed_roots: true,
        }
    }

    pub(crate) fn without_allowed_roots(mut self) -> Self {
        self.show_allowed_roots = false;
        self
    }

    pub(crate) fn render_write(error: Error) -> Self {
        Self::coded(error, DiagnosticCode::ErrRenderWrite)
    }

    pub(crate) fn write_output(error: WriteError) -> Self {
        let mut diagnostic = error.diagnostic().clone();
        let recovery_hints = error.recovery_hints().to_vec();
        let error = anyhow!(error);
        diagnostic.message = format!("{error:#}");
        Self {
            exit_code: class_exit(diagnostic.code.class()),
            diagnostic_code: Some(diagnostic.code),
            diagnostics: vec![diagnostic],
            recovery_hints,
            error,
            show_allowed_roots: true,
        }
    }
}

impl From<sc_composer::ConfigError> for CommandError {
    fn from(error: sc_composer::ConfigError) -> Self {
        Self::compose(error.into())
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if matches!(self.error.downcast_ref::<ComposeError>(), Some(ComposeError::Validation(error)) if !error.diagnostics().is_empty())
        {
            for (index, diagnostic) in self.diagnostics.iter().enumerate() {
                if index > 0 {
                    writeln!(f)?;
                }
                write!(
                    f,
                    "{}",
                    crate::commands::compose::format_diagnostic(diagnostic)
                )?;
            }
        } else if let Some(code) = self.diagnostic_code {
            write!(f, "{}: {:#}", code.as_str(), self.error)?;
        } else {
            write!(f, "{:#}", self.error)?;
        }
        if let Some(chain) = located_render_include_chain(&self.error) {
            write!(f, " | include_chain={chain}")?;
        }
        for hint in &self.recovery_hints {
            write!(f, "\nrecovery: {}", format_recovery_hint(hint))?;
        }
        Ok(())
    }
}

impl std::error::Error for CommandError {}

fn format_recovery_hint(hint: &RecoveryHint) -> String {
    match &hint.kind {
        RecoveryHintKind::InspectPath { path } => format!(
            "inspect {}",
            sc_composer_beads::error::escape_human_text(&path.display().to_string())
        ),
        _ => hint.to_string(),
    }
}

/// Return the include chain of a render error raised inside an included file,
/// formatted like validation diagnostics, so text output names it too.
fn located_render_include_chain(error: &Error) -> Option<String> {
    let ComposeError::Render(render) = error.downcast_ref::<ComposeError>()? else {
        return None;
    };
    let chain = &render.location()?.include_chain;
    (chain.len() > 1).then(|| sc_composer::include_chain_text(chain))
}

#[cfg(test)]
mod write_error_tests {
    #[test]
    fn append_precondition_error_preserves_json_path_and_escapes_recovery_text() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("records\u{202e}.jsonl");
        std::fs::write(&path, "{}").unwrap();
        let composed = sc_composer::ComposeResult {
            rendered_text: "{}".to_owned(),
            resolve_result: sc_composer::ResolveResult {
                resolved_path: "record.json.j2".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let native = sc_composer::write_composed(
            &composed,
            Some(&path),
            sc_composer::WriteOptions {
                dry_run: false,
                append: true,
            },
        )
        .unwrap_err();
        let error = super::CommandError::write_output(native);
        let envelope: serde_json::Value = serde_json::from_str(
            &serde_json::to_string_pretty(&sc_composer::DiagnosticEnvelope::new(
                serde_json::json!({}),
                error.diagnostics.clone(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            envelope["diagnostics"][0]["code"],
            "ERR_RENDER_APPEND_NO_FINAL_NEWLINE"
        );
        assert_eq!(envelope["diagnostics"][0]["path"], serde_json::json!(path));
        let human = error.to_string();
        assert!(!human.contains('\u{202e}'), "{human:?}");
        assert!(
            !human
                .chars()
                .any(|character| character.is_control() && character != '\n')
        );
        let hint = human
            .lines()
            .find(|line| line.starts_with("recovery: inspect "))
            .unwrap();
        assert!(hint.ends_with("records\\u{202E}.jsonl"), "{hint}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
    }
}

#[cfg(test)]
mod exit_class_tests {
    use super::class_exit;
    use sc_composer::{DiagnosticCode, ErrorClass, ErrorClass::*};

    const V190: &[(&str, ErrorClass, i32, Option<&str>)] =
        include!("../../sc-composer/tests/data/error_class_v190.in");

    #[test]
    fn every_code_keeps_its_v190_exit_status() {
        assert_eq!(V190.len(), DiagnosticCode::ALL.len());
        for (code, (wire, _, exit, _)) in DiagnosticCode::ALL.iter().zip(V190) {
            assert_eq!(code.as_str(), *wire);
            assert_eq!(class_exit(code.class()), *exit, "{wire}");
        }
    }
}

/// Exit status for each diagnostic class.
const fn class_exit(class: sc_composer::ErrorClass) -> i32 {
    use sc_composer::ErrorClass;
    match class {
        ErrorClass::Resolve | ErrorClass::Config => crate::exit_codes::USAGE_FAIL,
        ErrorClass::Include | ErrorClass::Validation | ErrorClass::Render | ErrorClass::Extract => {
            crate::exit_codes::VALIDATION_OR_RENDER_FAIL
        }
        ErrorClass::Notice => crate::exit_codes::SUCCESS,
    }
}
