//! Shared resolve/include preflight and its observer callbacks.
use crate::observer::{IncludeOutcomeEvent, ResolveAttemptEvent, ResolveOutcomeEvent};
use crate::path_utils::to_forward_slash;
use crate::{ComposeError, ComposeRequest, CompositionObserver, ExpandedTemplate, ResolveResult};

pub(crate) fn resolve_and_expand(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
    supplied: Option<(ResolveResult, ExpandedTemplate)>,
) -> Result<(ResolveResult, crate::include::ExpandedSource), ComposeError> {
    observer.on_resolve_attempt(&ResolveAttemptEvent {
        template: resolve_attempt_label(request),
    });
    let (resolve_result, preloaded) = match supplied {
        Some((resolved, expanded)) => (resolved, Some(expanded)),
        None => (
            crate::resolve_template_path(request).inspect_err(|error| {
                if let ComposeError::Resolve(resolve_error) = &error {
                    observer.on_resolve_outcome(&ResolveOutcomeEvent {
                        resolved_path: None,
                        attempted_paths: resolve_error.attempted_paths().to_vec(),
                        code: Some(resolve_error.code()),
                    });
                }
            })?,
            None,
        ),
    };
    observer.on_resolve_outcome(&ResolveOutcomeEvent {
        resolved_path: Some(resolve_result.resolved_path.clone()),
        attempted_paths: resolve_result.attempted_paths.clone(),
        code: None,
    });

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
                    include_chain: include_error.include_chain().to_vec(),
                    code: Some(include_error.code()),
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

fn resolve_attempt_label(request: &ComposeRequest) -> String {
    match &request.mode {
        crate::ComposeMode::Profile { kind, name } => format!("{kind:?}:{name}"),
        crate::ComposeMode::File { template_path } => to_forward_slash(template_path),
    }
}
