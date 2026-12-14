use crate::CommandError;
use sc_composer::{ComposeRequest, ExpandedTemplate, Frontmatter, ResolveResult};

pub(super) fn preflight_template(
    request: &ComposeRequest,
) -> Result<(ResolveResult, ExpandedTemplate, Vec<Frontmatter>), CommandError> {
    let resolve_result =
        sc_composer::resolve_template_path(request).map_err(CommandError::compose)?;
    let expanded = sc_composer::expand_includes(
        &resolve_result.resolved_path,
        &request.root,
        &request.policy,
    )
    .map_err(CommandError::compose)?;
    let root_passes = expanded
        .frontmatters
        .iter()
        .find_map(|(path, passes)| (path == &resolve_result.resolved_path).then(|| passes.clone()))
        .unwrap_or_default();
    Ok((resolve_result, expanded, root_passes))
}
