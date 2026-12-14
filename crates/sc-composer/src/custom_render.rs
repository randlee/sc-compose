//! Single-pass composition with caller-supplied expression delimiters.

use std::collections::BTreeMap;
use std::path::Path;

use crate::error::{ConfigError, ValidationError};
use crate::{
    ComposeError, ComposeRequest, ComposeResult, CompositionObserver, DiagnosticCode,
    ExpandedTemplate, ParsedTemplate, RenderOutcomeEvent, Renderer, ResolveResult,
};

/// Compose with custom expression delimiters and emit observer callbacks.
///
/// This preserves the CLI's single-pass custom-delimiter context and output.
///
/// # Errors
/// Returns [`ComposeError`] for resolution, expansion, validation, or rendering failures.
pub fn compose_with_delimiters(
    request: &ComposeRequest,
    open: &str,
    close: &str,
    observer: &mut dyn CompositionObserver,
) -> Result<ComposeResult, ComposeError> {
    let (report, expanded) = crate::validate_with_observer_and_delimiters_with_expansion(
        request,
        observer,
        Some((open, close)),
    )?;
    if !report.ok {
        return Err(ValidationError::from_diagnostics(report.errors).into());
    }
    let rendered = render_with_custom_delimiters(
        request,
        observer,
        &expanded,
        &report.resolve_result,
        open,
        close,
    )?;
    let rendered_text = crate::composer::assemble_composed_output(
        &rendered,
        request,
        expanded.resolved_files.len() > 1 && expanded.text.ends_with("\r\n"),
    );
    let variable_sources =
        custom_variable_sources(request, &expanded, &report.resolve_result.resolved_path);
    Ok(ComposeResult {
        rendered_text,
        failing_pass: None,
        variable_sources,
        warnings: report.warnings,
        resolve_result: report.resolve_result,
        resolved_files: expanded.resolved_files,
        composition_fingerprint: expanded.composition_fingerprint,
    })
}

fn custom_render_context(
    request: &ComposeRequest,
    expanded: &ExpandedTemplate,
    resolved_path: &Path,
) -> BTreeMap<String, crate::InputValue> {
    let mut state = crate::validation::collect_custom_render_state(request, expanded);
    crate::validation::inject_custom_builtin_vars(&mut state, resolved_path);
    state
        .context
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}

fn render_with_custom_delimiters(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
    expanded: &ExpandedTemplate,
    resolve_result: &ResolveResult,
    open: &str,
    close: &str,
) -> Result<String, ComposeError> {
    let root_passes = expanded
        .frontmatters
        .iter()
        .find_map(|(path, passes)| (path == &resolve_result.resolved_path).then(|| passes.clone()))
        .unwrap_or_default();
    let parsed = ParsedTemplate::from_parts_validated(root_passes.clone(), expanded.text.clone())?;
    let template_name = resolve_result
        .resolved_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("inline")
        .to_owned();
    let json_escape_mode = crate::resolve_json_escape_mode(
        request.policy.json_escape_mode,
        root_passes
            .first()
            .and_then(crate::Frontmatter::json_escape_mode),
    );
    let template_body = custom_template_body(parsed.body(), expanded);
    let rendered_text =
        Renderer::with_delimiters_and_json_escape_mode(open, close, json_escape_mode)
            .map_err(|error| {
                ConfigError::new(DiagnosticCode::ErrConfigParse, error.to_string())
                    .with_source(error)
            })?
            .render_named(
                &template_name,
                &template_body,
                custom_render_context(request, expanded, &resolve_result.resolved_path),
            )
            .map_err(|error| {
                error.located_in(
                    expanded,
                    &resolve_result.resolved_path,
                    &request.root,
                    &request.policy,
                )
            })
            .inspect_err(|error| {
                observer.on_render_outcome(&RenderOutcomeEvent {
                    rendered_bytes: None,
                    code: error.code(),
                });
            })?;
    observer.on_render_outcome(&RenderOutcomeEvent {
        rendered_bytes: Some(rendered_text.len()),
        code: None,
    });
    Ok(rendered_text)
}

fn custom_template_body(body: &str, expanded: &ExpandedTemplate) -> String {
    if expanded.resolved_files.len() > 1 && body.ends_with("\r\n") {
        // An empty comment keeps the lexer from stripping the preceding CRLF.
        format!("{body}{{# D8 #}}")
    } else {
        body.to_owned()
    }
}

fn custom_variable_sources(
    request: &ComposeRequest,
    expanded: &ExpandedTemplate,
    resolved_path: &Path,
) -> BTreeMap<crate::VariableName, crate::VariableSource> {
    let mut sources = BTreeMap::new();
    for (path, frontmatters) in &expanded.frontmatters {
        let source = if path == resolved_path {
            crate::VariableSource::FrontmatterDefault
        } else {
            crate::VariableSource::IncludedDefault
        };
        for frontmatter in frontmatters {
            for name in frontmatter.defaults().keys() {
                sources.entry(name.clone()).or_insert(source.clone());
            }
        }
    }
    for name in request.vars_defaults.keys() {
        sources.insert(name.clone(), crate::VariableSource::TemplateInputDefault);
    }
    for name in request.vars_env.keys() {
        sources.insert(name.clone(), crate::VariableSource::Environment);
    }
    for name in request.vars_input.keys() {
        sources.insert(name.clone(), crate::VariableSource::ExplicitInput);
    }
    sources
}
