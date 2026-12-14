//! Shared all-pass request contract.
use crate::{
    ComposeError, ComposeRequest, ConfigError, Diagnostic, DiagnosticCode, DiagnosticSeverity,
    ExpandedTemplate,
};

pub(crate) fn check(
    policy: Option<&crate::MultiPassPolicy>,
    request: &ComposeRequest,
    expanded: &ExpandedTemplate,
    path: &std::path::Path,
    render: bool,
) -> Result<Option<Diagnostic>, ComposeError> {
    if policy.is_none() {
        return Ok(None);
    }
    let count = expanded.root_passes(&[path]).len();
    if count <= 1 {
        return Ok(Some(Diagnostic::new(
            DiagnosticSeverity::Warning,
            DiagnosticCode::WarnConfigSinglePassAllFallback,
            "--all requested for a template without stacked headers; proceeding in single-pass mode",
        )));
    }
    if render && request.policy.passes.len() != count {
        return Err(ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            format!(
                "--all requires exactly {count} --pass N groups for this template, got {}",
                request.policy.passes.len()
            ),
        )
        .into());
    }
    Ok(None)
}
