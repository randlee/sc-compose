use super::core::{ErrorCore, error_accessors};
use super::display::format_diagnostic_message;
use super::recovery::{RecoveryHint, RecoveryHintKind};
use crate::Diagnostic;
use crate::diagnostics::DiagnosticCode;
use crate::messages::DUPLICATE_FRONTMATTER_VARIABLE;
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
            crate::fill(DUPLICATE_FRONTMATTER_VARIABLE, &[&variable]),
        )
        .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
            key: "required_variables".to_owned(),
        }))
    }

    pub(crate) fn with_source(
        mut self,
        source: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        self.core.source = Some(Box::new(source));
        self
    }

    /// Return the diagnostics preserved for this validation failure.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.core.details
    }
}

error_accessors!(ValidationError, validation);
