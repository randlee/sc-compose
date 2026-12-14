//! Canonical diagnostic projection shared by adapters and checked validation.

use crate::{ComposeError, Diagnostic, DiagnosticCode, DiagnosticSeverity};

impl ComposeError {
    /// Project this error into stable structured diagnostics.
    #[must_use]
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        compose_error_diagnostics(self)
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
            config_diagnostic_message(config),
        )],
    }
}

/// Build the diagnostic for a render error, naming the source file, line and
/// include chain when the error was located (ADR-0026 D10).
fn render_diagnostic(render: &crate::RenderError) -> Diagnostic {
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

fn config_diagnostic_message(error: &crate::ConfigError) -> String {
    let mut message = error.message().to_owned();
    super::display::append_source_chain(&mut message, error);
    message
}
