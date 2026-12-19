//! Shared resolve/include preflight and its observer callbacks.
use crate::observer::IncludeOutcomeEvent;
use crate::{ComposeError, ComposeRequest, CompositionObserver, ExpandedTemplate, ResolveResult};

pub(crate) fn resolve_and_expand(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
    supplied: Option<(ResolveResult, ExpandedTemplate)>,
) -> Result<(ResolveResult, crate::include::ExpandedSource), ComposeError> {
    let (resolved, preloaded) = match supplied {
        Some((resolved, expanded)) => (Some(resolved), Some(expanded)),
        None => (None, None),
    };
    let resolve_result =
        crate::resolver::resolve_template_with_observer(request, observer, resolved)?;

    let expanded = if let Some(expanded) = preloaded {
        crate::include::ExpandedSource {
            template: expanded,
            origins: crate::include::SourceOrigins::default(),
        }
    } else {
        crate::include::expand_with_origins(
            &resolve_result.resolved_path,
            &request.root,
            &request.policy,
        )
        .inspect_err(|error| {
            if let ComposeError::Include(include_error) = &error {
                observer.on_include_outcome(&IncludeOutcomeEvent {
                    resolved_files: Vec::new(),
                    include_chain: crate::details::include_chain(include_error).to_vec(),
                    code: include_error.code().map(crate::error::diagnostic_code),
                });
            }
        })?
    };
    observer.on_include_outcome(&IncludeOutcomeEvent {
        resolved_files: expanded.template.resolved_files.clone(),
        include_chain: Vec::new(),
        code: None,
    });
    Ok((resolve_result, expanded))
}
