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

/// Bind ordered input groups after expansion, preserving all request defaults.
pub(crate) fn prepare<'a>(
    request: &'a ComposeRequest,
    policy: Option<&crate::MultiPassPolicy>,
    expanded: &ExpandedTemplate,
    path: &std::path::Path,
) -> std::borrow::Cow<'a, ComposeRequest> {
    let Some(crate::MultiPassPolicy::Inputs(groups)) = policy else {
        return std::borrow::Cow::Borrowed(request);
    };
    let mut prepared = request.clone();
    let headers = expanded.root_passes(&[path]);
    prepared.policy.passes = groups
        .iter()
        .enumerate()
        .map(|(index, defaults)| crate::PassConfig {
            pass_number: headers.get(index).map_or_else(
                crate::types::default_pass_number,
                crate::Frontmatter::pass_number,
            ),
            defaults: defaults.clone(),
            ..crate::PassConfig::default()
        })
        .collect();
    for group in groups {
        prepared.vars_input.extend(group.clone());
    }
    std::borrow::Cow::Owned(prepared)
}
