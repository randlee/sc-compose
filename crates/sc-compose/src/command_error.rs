use std::fmt;

use anyhow::{Error, anyhow};
use sc_composer::{
    ComposeError, Diagnostic, DiagnosticCode, DiagnosticSeverity, RecoveryHint, RecoveryHintKind,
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
            diagnostics: vec![Diagnostic::new(
                DiagnosticSeverity::Error,
                DiagnosticCode::ErrCliUsage,
                format!("{error:#}"),
            )],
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
            diagnostics: compose_error_diagnostics(&error),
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

    pub(crate) fn render_append(
        error: Error,
        diagnostic_code: DiagnosticCode,
        recovery_hints: Vec<RecoveryHint>,
    ) -> Self {
        Self {
            exit_code: crate::exit_codes::VALIDATION_OR_RENDER_FAIL,
            diagnostic_code: Some(diagnostic_code),
            diagnostics: vec![append_diagnostic(
                diagnostic_code,
                format!("{error:#}"),
                &recovery_hints,
            )],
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
        if let Some(code) = self.diagnostic_code {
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

/// Build the error diagnostic, naming the path of an inspect-path hint so the
/// `--json` envelope, which carries diagnostics only, keeps the recovery target.
fn append_diagnostic(
    code: DiagnosticCode,
    message: String,
    recovery_hints: &[RecoveryHint],
) -> Diagnostic {
    let diagnostic = Diagnostic::new(DiagnosticSeverity::Error, code, message);
    match recovery_hints.iter().find_map(|hint| match &hint.kind {
        RecoveryHintKind::InspectPath { path } => Some(path.clone()),
        _ => None,
    }) {
        Some(path) => diagnostic.with_path(path),
        None => diagnostic,
    }
}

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

fn compose_error_diagnostics(error: &ComposeError) -> Vec<Diagnostic> {
    match error {
        ComposeError::Validation(validation) if !validation.diagnostics().is_empty() => {
            validation.diagnostics().to_vec()
        }
        ComposeError::Resolve(resolve) => vec![Diagnostic::new(
            DiagnosticSeverity::Error,
            resolve.code(),
            resolve.message(),
        )],
        ComposeError::Include(include) => vec![
            Diagnostic::new(DiagnosticSeverity::Error, include.code(), include.message())
                .with_include_chain(include.include_chain().to_vec()),
        ],
        ComposeError::Validation(validation) => vec![Diagnostic::new(
            DiagnosticSeverity::Error,
            validation.code(),
            validation.message(),
        )],
        ComposeError::Render(render) => vec![render_diagnostic(render)],
        ComposeError::Config(config) => vec![Diagnostic::new(
            DiagnosticSeverity::Error,
            config.code(),
            config.message(),
        )],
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

/// Build the diagnostic for a render error, naming the source file, line and
/// include chain when the error was located (ADR-0026 D10).
fn render_diagnostic(render: &sc_composer::RenderError) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(
        DiagnosticSeverity::Error,
        render.code().unwrap_or(DiagnosticCode::ErrRenderWrite),
        render.message(),
    );
    if let Some(location) = render.location() {
        diagnostic = diagnostic
            .with_path(location.path.clone())
            .with_include_chain(location.include_chain.clone());
        diagnostic.line = Some(location.line);
        diagnostic.column = render.column();
    } else if let Some(path) = render.pass_input_path() {
        diagnostic = diagnostic.with_path(path.to_owned());
    }
    diagnostic
}

fn compose_error_recovery_hints(error: &ComposeError) -> Vec<RecoveryHint> {
    match error {
        ComposeError::Validation(error) => error.recovery_hints().to_vec(),
        ComposeError::Config(error) => error.recovery_hints().to_vec(),
        ComposeError::Resolve(_) | ComposeError::Include(_) | ComposeError::Render(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_diagnostic_keeps_error_chain_without_changing_text_display() {
        let error = CommandError::usage(anyhow!("root cause").context("operation failed"));
        assert_eq!(error.to_string(), "operation failed: root cause");
        assert_eq!(error.diagnostics.len(), 1);
        assert_eq!(error.diagnostics[0].code, DiagnosticCode::ErrCliUsage);
        assert_eq!(error.diagnostics[0].message, "operation failed: root cause");
    }
}
