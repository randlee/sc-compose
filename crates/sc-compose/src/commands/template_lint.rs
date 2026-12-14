use crate::CommandError;
pub(crate) use sc_composer::TemplateContractsReport;
use sc_composer::{ComposeRequest, ConfiningRoot, Diagnostic};
use std::path::Path;

pub(crate) fn lint_request(request: &ComposeRequest) -> Result<Vec<Diagnostic>, CommandError> {
    sc_composer::lint_request(request).map_err(CommandError::compose)
}

pub(crate) fn lint_repository_templates(
    root: &Path,
    allowed_roots: &[ConfiningRoot],
) -> Result<TemplateContractsReport, CommandError> {
    sc_composer::lint_repository_templates(root, allowed_roots).map_err(CommandError::compose)
}
