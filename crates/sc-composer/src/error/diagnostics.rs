//! Canonical diagnostic projection shared by adapters and checked validation.

use crate::{ComposeError, Diagnostic, DiagnosticCode, DiagnosticSeverity};

impl ComposeError {
    /// Project this error into stable structured diagnostics.
    #[must_use]
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        let (code, message) = match self {
            ComposeError::Validation(validation) if !validation.diagnostics().is_empty() => {
                return validation.diagnostics().to_vec();
            }
            ComposeError::Resolve(resolve) => (resolve.code(), resolve.message().to_owned()),
            ComposeError::Validation(validation) => {
                (validation.code(), validation.message().to_owned())
            }
            ComposeError::Include(include) => {
                let code = include.code().map(super::diagnostic_code);
                return vec![
                    Diagnostic::new(
                        DiagnosticSeverity::Error,
                        code.unwrap_or(DiagnosticCode::ErrRenderWrite),
                        include.message(),
                    )
                    .with_include_chain(crate::details::include_chain(include).to_vec()),
                ];
            }
            ComposeError::Render(render) => return vec![render_diagnostic(render)],
            ComposeError::Config(config) => {
                let mut message = config.message().to_owned();
                super::display::append_source_chain(&mut message, config);
                return vec![Diagnostic::new(
                    DiagnosticSeverity::Error,
                    config.code(),
                    message,
                )];
            }
        };
        vec![Diagnostic::new(DiagnosticSeverity::Error, code, message)]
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
