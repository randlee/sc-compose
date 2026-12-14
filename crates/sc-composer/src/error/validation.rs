use std::backtrace::Backtrace;

use super::core::ErrorCore;
use super::display::format_diagnostic_message;
use super::recovery::{RecoveryHint, RecoveryHintKind};
use crate::Diagnostic;
use crate::diagnostics::DiagnosticCode;
use crate::types::VariableName;

/// Canonical validation error family.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct ValidationError {
    core: ErrorCore<Vec<Diagnostic>, Vec<RecoveryHint>>,
}

impl ValidationError {
    /// Create a new validation error.
    #[must_use]
    pub(crate) fn new(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            core: ErrorCore::new(code, message, Vec::new()),
        }
    }

    /// Create a validation error from a full diagnostics set.
    #[must_use]
    pub(crate) fn from_diagnostics(diagnostics: Vec<Diagnostic>) -> Self {
        let code = diagnostics
            .first()
            .map_or(DiagnosticCode::ErrValEmpty, |diagnostic| diagnostic.code);
        let message = diagnostics
            .iter()
            .map(format_diagnostic_message)
            .collect::<Vec<_>>()
            .join("\n");
        let mut error = Self {
            core: ErrorCore::new(code, message, diagnostics),
        };
        if let Some(path) = error
            .core
            .details
            .iter()
            .find_map(|diagnostic| diagnostic.path.clone())
        {
            error =
                error.with_recovery_hint(RecoveryHint::new(RecoveryHintKind::InspectPath { path }));
        }
        error
    }

    /// Create a duplicate-frontmatter validation error.
    #[must_use]
    pub(crate) fn duplicate_variable(variable: &VariableName) -> Self {
        Self::new(
            DiagnosticCode::ErrValDuplicate,
            format!("duplicate frontmatter variable declaration: {variable}"),
        )
        .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
            key: "required_variables".to_owned(),
        }))
    }

    /// Create a validation error for an invalid input-value shape.
    #[must_use]
    pub(crate) fn invalid_input_value(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self::new(code, message)
    }

    /// Attach a structured recovery hint.
    #[must_use]
    pub(crate) fn with_recovery_hint(mut self, recovery_hint: RecoveryHint) -> Self {
        self.core.recovery_hints.push(recovery_hint);
        self
    }

    /// Return the stable diagnostic code when one is available.
    #[must_use]
    pub const fn code(&self) -> DiagnosticCode {
        self.core.code
    }

    /// Return structured recovery hints.
    #[must_use]
    pub fn recovery_hints(&self) -> &[RecoveryHint] {
        &self.core.recovery_hints
    }

    /// Return the diagnostics preserved for this validation failure.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.core.details
    }

    /// Return the human-readable message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.core.message
    }

    /// Return the captured backtrace.
    pub const fn backtrace(&self) -> &Backtrace {
        &self.core.backtrace
    }
}
