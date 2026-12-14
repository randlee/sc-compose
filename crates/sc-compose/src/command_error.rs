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
}

impl CommandError {
    pub(crate) fn usage(error: Error) -> Self {
        Self {
            exit_code: crate::exit_codes::USAGE_FAIL,
            diagnostic_code: None,
            diagnostics: Vec::new(),
            recovery_hints: Vec::new(),
            error,
        }
    }

    pub(crate) fn usage_with_code(error: Error, diagnostic_code: DiagnosticCode) -> Self {
        Self::usage_with_code_and_hints(error, diagnostic_code, Vec::new())
    }

    pub(crate) fn usage_with_code_and_hints(
        error: Error,
        diagnostic_code: DiagnosticCode,
        recovery_hints: Vec<RecoveryHint>,
    ) -> Self {
        Self {
            exit_code: crate::exit_codes::USAGE_FAIL,
            diagnostic_code: Some(diagnostic_code),
            diagnostics: vec![Diagnostic::new(
                DiagnosticSeverity::Error,
                diagnostic_code,
                format!("{error:#}"),
            )],
            recovery_hints,
            error,
        }
    }

    pub(crate) fn compose(error: ComposeError) -> Self {
        let exit_code = match &error {
            ComposeError::Validation(_) | ComposeError::Render(_) | ComposeError::Include(_) => {
                crate::exit_codes::VALIDATION_OR_RENDER_FAIL
            }
            ComposeError::Resolve(_) | ComposeError::Config(_) => crate::exit_codes::USAGE_FAIL,
        };
        Self {
            exit_code,
            diagnostic_code: error.code(),
            diagnostics: error.diagnostics(),
            recovery_hints: compose_error_recovery_hints(&error),
            error: anyhow!(error),
        }
    }

    pub(crate) fn render_write(error: Error) -> Self {
        Self {
            exit_code: crate::exit_codes::VALIDATION_OR_RENDER_FAIL,
            diagnostic_code: Some(DiagnosticCode::ErrRenderWrite),
            diagnostics: vec![Diagnostic::new(
                DiagnosticSeverity::Error,
                DiagnosticCode::ErrRenderWrite,
                format!("{error:#}"),
            )],
            recovery_hints: Vec::new(),
            error,
        }
    }

    pub(crate) fn write_output(error: WriteError) -> Self {
        let mut diagnostic = error.diagnostic().clone();
        let recovery_hints = error.recovery_hints().to_vec();
        let error = anyhow!(error);
        diagnostic.message = format!("{error:#}");
        Self {
            exit_code: crate::exit_codes::VALIDATION_OR_RENDER_FAIL,
            diagnostic_code: Some(diagnostic.code),
            diagnostics: vec![diagnostic],
            recovery_hints,
            error,
        }
    }

    pub(crate) fn render_check(error: sc_composer::OutputCheckError) -> Self {
        let diagnostic_code = error.diagnostics.first().map(|diagnostic| diagnostic.code);
        let message = error.to_string();
        Self {
            exit_code: crate::exit_codes::VALIDATION_OR_RENDER_FAIL,
            diagnostic_code,
            diagnostics: error.diagnostics,
            recovery_hints: Vec::new(),
            error: anyhow!(message),
        }
    }

    pub(crate) fn stdin_double_read() -> Self {
        Self {
            exit_code: crate::exit_codes::VALIDATION_OR_RENDER_FAIL,
            diagnostic_code: Some(DiagnosticCode::ErrRenderStdinDoubleRead),
            diagnostics: vec![Diagnostic::new(
                DiagnosticSeverity::Error,
                DiagnosticCode::ErrRenderStdinDoubleRead,
                "guidance and prompt cannot both read from stdin",
            )],
            recovery_hints: Vec::new(),
            error: anyhow!("guidance and prompt cannot both read from stdin"),
        }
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
        RecoveryHintKind::RunCommand { command } => format!("run `{command}`"),
        RecoveryHintKind::InspectPath { path } => format!(
            "inspect {}",
            sc_composer_beads::error::escape_human_text(&path.display().to_string())
        ),
        RecoveryHintKind::ProvideVariable { variable } => {
            format!("provide variable `{}`", variable.as_str())
        }
        RecoveryHintKind::ReviewConfiguration { key } => {
            format!("review configuration: {key}")
        }
        RecoveryHintKind::InspectInput { description } => {
            format!("inspect input: {description}")
        }
        RecoveryHintKind::DisambiguateOccurrences { description } => {
            format!("disambiguate occurrences: {description}")
        }
        RecoveryHintKind::UnsupportedConstruct { description } => {
            format!("replace unsupported construct: {description}")
        }
    }
}

/// Return the include chain of a render error raised inside an included file,
/// formatted like validation diagnostics, so text output names it too.
fn located_render_include_chain(error: &Error) -> Option<String> {
    let ComposeError::Render(render) = error.downcast_ref::<ComposeError>()? else {
        return None;
    };
    let chain = &render.location()?.include_chain;
    (chain.len() > 1).then(|| {
        chain
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(" -> ")
    })
}

fn compose_error_recovery_hints(error: &ComposeError) -> Vec<RecoveryHint> {
    match error {
        ComposeError::Validation(error) => error.recovery_hints().to_vec(),
        ComposeError::Config(error) => error.recovery_hints().to_vec(),
        ComposeError::Resolve(_) | ComposeError::Include(_) | ComposeError::Render(_) => Vec::new(),
    }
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
        let envelope =
            crate::json_output::envelope(serde_json::json!({}), error.diagnostics.clone());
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
