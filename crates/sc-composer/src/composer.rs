//! End-to-end composition orchestration.

use std::collections::BTreeMap;
use std::path::Path;

use crate::ComposeError;
use crate::diagnostics::DiagnosticCode;
use crate::error::{ConfigError, ValidationError};
use crate::frontmatter::{Frontmatter, ParsedTemplate};
use crate::include::expand_includes;
use crate::observer::{
    CompositionObserver, IncludeOutcomeEvent, NoopObserver, PassEndEvent, PassStartEvent,
    RenderOutcomeEvent, ResolveAttemptEvent, ResolveOutcomeEvent, ValidationOutcomeEvent,
};
use crate::path_utils::to_forward_slash;
use crate::render_check::{OutputFormat, check_rendered_output};
use crate::renderer::Renderer;
use crate::resolver::resolve_template_path;
use crate::types::{ComposeRequest, ComposeResult, InputValue, PassConfig, VariableName};

/// Compose a request end to end: resolve, expand includes, validate, render,
/// and assemble output blocks.
///
/// # Errors
///
/// Returns [`ComposeError`] for operational failures and fatal validation or
/// render failures.
pub fn compose(request: &ComposeRequest) -> Result<ComposeResult, ComposeError> {
    let mut observer = NoopObserver;
    compose_with_observer(request, &mut observer)
}

/// Compose a request end to end while emitting observer callbacks.
///
/// # Errors
///
/// Returns [`ComposeError`] for operational failures and fatal validation or
/// render failures.
pub fn compose_with_observer(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
) -> Result<ComposeResult, ComposeError> {
    compose_with_observer_and_delimiters(request, observer, None)
}

/// Compose using optional variable delimiters for validation and rendering.
///
/// Custom delimiters render the template in one pass, including when its
/// frontmatter contains multiple pass declarations.
///
/// # Errors
/// Returns an error for resolution, validation, or rendering failures.
pub fn compose_with_observer_and_delimiters(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
    variable_delimiters: Option<(&str, &str)>,
) -> Result<ComposeResult, ComposeError> {
    observer.on_resolve_attempt(&ResolveAttemptEvent {
        template: resolve_attempt_label(request),
    });
    let resolve_result = match resolve_template_path(request) {
        Ok(result) => {
            observer.on_resolve_outcome(&ResolveOutcomeEvent {
                resolved_path: Some(result.resolved_path.clone()),
                attempted_paths: result.attempted_paths.clone(),
                code: None,
            });
            result
        }
        Err(error) => {
            notify_resolve_error(observer, &error);
            return Err(error);
        }
    };
    let expanded = expand_includes(
        &resolve_result.resolved_path,
        &request.root,
        &request.policy,
    )
    .inspect_err(|error| {
        notify_include_error(observer, error);
    })?;
    observer.on_include_outcome(&IncludeOutcomeEvent {
        resolved_files: expanded.resolved_files.clone(),
        include_chain: Vec::new(),
        code: None,
    });

    compose_expanded(
        request,
        observer,
        resolve_result,
        expanded,
        variable_delimiters,
    )
}

/// Compose using a template expansion that was already resolved and read.
///
/// This entry point is for callers that perform a preflight expansion before
/// rendering. It emits the normal resolve/include observer events and then
/// reuses the supplied expansion without reading the template files again.
///
/// # Errors
///
/// Returns [`ComposeError`] for fatal validation or render failures.
pub fn compose_with_observer_and_expanded(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
    resolve_result: crate::ResolveResult,
    expanded: crate::ExpandedTemplate,
) -> Result<ComposeResult, ComposeError> {
    observer.on_resolve_attempt(&ResolveAttemptEvent {
        template: resolve_attempt_label(request),
    });
    observer.on_resolve_outcome(&ResolveOutcomeEvent {
        resolved_path: Some(resolve_result.resolved_path.clone()),
        attempted_paths: resolve_result.attempted_paths.clone(),
        code: None,
    });
    observer.on_include_outcome(&IncludeOutcomeEvent {
        resolved_files: expanded.resolved_files.clone(),
        include_chain: Vec::new(),
        code: None,
    });

    compose_expanded(request, observer, resolve_result, expanded, None)
}

fn compose_expanded(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
    resolve_result: crate::ResolveResult,
    expanded: crate::ExpandedTemplate,
    variable_delimiters: Option<(&str, &str)>,
) -> Result<ComposeResult, ComposeError> {
    let (mut validation_report, mut validation_state) = crate::validation::validate_expanded(
        request,
        &expanded,
        resolve_result,
        variable_delimiters,
    );
    let validation_outcome = ValidationOutcomeEvent {
        warnings: std::mem::take(&mut validation_report.warnings),
        errors: std::mem::take(&mut validation_report.errors),
    };
    observer.on_validation_outcome(&validation_outcome);
    fail_if_invalid(validation_outcome.errors)?;

    let (rendered_text, failing_pass) = render_expanded(
        request,
        observer,
        &expanded,
        &mut validation_state,
        &validation_report.resolve_result.resolved_path,
        variable_delimiters,
    )?;
    report_rendered_bytes(observer, rendered_text.len());
    let rendered_text = assemble_composed_output(
        &rendered_text,
        request,
        expanded.resolved_files.len() > 1 && expanded.text.ends_with("\r\n"),
    );

    Ok(ComposeResult {
        rendered_text,
        failing_pass,
        resolved_files: expanded.resolved_files,
        resolve_result: validation_report.resolve_result,
        variable_sources: validation_state.variable_sources,
        warnings: validation_outcome.warnings,
        composition_fingerprint: expanded.composition_fingerprint,
    })
}

fn assemble_composed_output(
    rendered_text: &str,
    request: &ComposeRequest,
    preserve_crlf: bool,
) -> String {
    if preserve_crlf
        && rendered_text.ends_with("\r\n")
        && request.guidance_block.as_deref().is_none_or(str::is_empty)
        && request.user_prompt.as_deref().is_none_or(str::is_empty)
    {
        format!("{}\r\n", rendered_text.trim_end())
    } else {
        assemble_output(
            rendered_text,
            request.guidance_block.as_deref(),
            request.user_prompt.as_deref(),
        )
    }
}

/// Render the expanded template: every stacked pass, or the single body.
/// Engine errors are located in their source file (ADR-0026 D10); only the
/// first rendered pass sees the expanded source text.
fn render_expanded(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
    expanded: &crate::ExpandedTemplate,
    validation_state: &mut crate::validation::ValidationState,
    resolved_path: &Path,
    variable_delimiters: Option<(&str, &str)>,
) -> Result<(String, Option<u8>), ComposeError> {
    let preserve_crlf = expanded.resolved_files.len() > 1 && expanded.text.ends_with("\r\n");
    let parsed = parsed_root_template(expanded, resolved_path);
    let template_name = resolved_template_name(resolved_path);
    let locate = |error: crate::RenderError| {
        error.located_in(expanded, resolved_path, &request.root, &request.policy)
    };
    let rendered = if parsed.passes().len() > 1 && variable_delimiters.is_none() {
        let contexts = build_pass_contexts(
            parsed.passes(),
            &request.policy.passes,
            validation_state,
            resolved_path,
        );
        let passes = render_all_with_observer(
            &parsed,
            &contexts,
            (&template_name, Some(resolved_path)),
            observer,
            &locate,
            crate::resolve_json_escape_mode(
                request.policy.json_escape_mode,
                parsed.frontmatter().and_then(Frontmatter::json_escape_mode),
            ),
            (
                Some(OutputFormat::from_template_path(resolved_path)),
                preserve_crlf,
            ),
        )?;
        (passes.body, passes.failing_pass)
    } else {
        let mode = crate::resolve_json_escape_mode(
            request.policy.json_escape_mode,
            parsed.frontmatter().and_then(Frontmatter::json_escape_mode),
        );
        let renderer = if let Some((open, close)) = variable_delimiters {
            Renderer::with_delimiters_and_json_escape_mode(open, close, mode).map_err(|error| {
                ConfigError::new(
                    DiagnosticCode::ErrConfigParse,
                    match std::error::Error::source(&error) {
                        Some(source) => format!("{error}: {source}"),
                        None => error.to_string(),
                    },
                )
            })?
        } else {
            Renderer::with_json_escape_mode(mode)
        }
        .preserve_trailing_newline(preserve_crlf);
        (
            renderer
                .render_named(
                    &template_name,
                    &expanded.text,
                    build_render_context(validation_state, resolved_path),
                )
                .map_err(locate)
                .inspect_err(|error| {
                    observer.on_render_outcome(&RenderOutcomeEvent {
                        rendered_bytes: None,
                        code: error.code(),
                    });
                })?,
            None,
        )
    };
    Ok(rendered)
}

fn report_rendered_bytes(observer: &mut dyn CompositionObserver, count: usize) {
    observer.on_render_outcome(&RenderOutcomeEvent {
        rendered_bytes: Some(count),
        code: None,
    });
}

fn parsed_root_template(
    expanded: &crate::ExpandedTemplate,
    resolved_path: &std::path::Path,
) -> ParsedTemplate {
    let root_passes = expanded
        .frontmatters
        .iter()
        .find_map(|(path, passes)| (path == resolved_path).then(|| passes.clone()))
        .unwrap_or_default();
    ParsedTemplate::from_parts(root_passes, expanded.text.clone())
}

/// Render all passes in sequence for a parsed multi-pass template.
///
/// # Errors
///
/// Returns [`ComposeError`] when the number of contexts does not match the
/// number of passes, when a context pass number does not match the parsed
/// header pass number, or when rendering any pass fails.
pub fn render_all(
    parsed: &ParsedTemplate,
    contexts: &[(u8, BTreeMap<VariableName, InputValue>)],
) -> Result<String, ComposeError> {
    let contexts = contexts
        .iter()
        .enumerate()
        .map(|(index, (number, variables))| {
            let defaults = parsed.passes().get(index).map(Frontmatter::defaults);
            (*number, pass_render_context(defaults, variables, None))
        })
        .collect::<Vec<_>>();
    let mut observer = NoopObserver;
    render_all_with_observer(
        parsed,
        &contexts,
        ("inline", None),
        &mut observer,
        &|error| error,
        crate::JsonEscapeMode::Auto,
        (None, false),
    )
    .map(|rendered| rendered.body)
}

/// Protect next-higher-brace expressions from lower-brace rendering passes.
#[must_use]
pub fn protect_higher_braces(text: &str, brace_count: usize) -> String {
    let higher_brace_count = brace_count + 1;
    let open_delim = "{".repeat(higher_brace_count);
    let close_delim = "}".repeat(higher_brace_count);

    if !text.contains(&open_delim) {
        return text.to_owned();
    }

    let lower_open = "{".repeat(brace_count);
    let lower_close = "}".repeat(brace_count);
    let mut result = String::with_capacity(text.len());
    let mut cursor = 0;
    while cursor < text.len() {
        let rest = &text[cursor..];
        if rest.starts_with("{#") || rest.starts_with("{%") {
            let Some(tag) = crate::jinja_lexer::tag_at(text, cursor) else {
                result.push_str(rest);
                break;
            };
            let end = if tag.kind == crate::jinja_lexer::TagKind::Block
                && crate::jinja_lexer::keyword(&text[tag.open + 2..tag.end - 2]) == Some("raw")
            {
                crate::jinja_lexer::raw_end(text, tag.end).unwrap_or(text.len())
            } else {
                tag.end
            };
            result.push_str(&text[cursor..end]);
            cursor = end;
        } else if rest.starts_with(&open_delim) {
            let after_open = cursor + open_delim.len();
            let Some(end) = crate::jinja_lexer::quoted_close(text, after_open, &close_delim) else {
                result.push_str(rest);
                break;
            };
            if text[cursor..end].contains("{%") {
                result.push_str(&lower_open);
                result.push(' ');
                result.push_str(&serde_json::json!(&text[cursor..end]).to_string());
                result.push_str(" | safe ");
                result.push_str(&lower_close);
            } else {
                result.push_str("{% raw %}");
                result.push_str(&text[cursor..end]);
                if text[end..].starts_with('\n') || text[end..].starts_with("\r\n") {
                    result.push_str("{% endraw +%}");
                } else {
                    result.push_str("{% endraw %}");
                }
            }
            cursor = end;
        } else if rest.starts_with(&lower_open) {
            let Some(end) =
                crate::jinja_lexer::quoted_close(text, cursor + lower_open.len(), &lower_close)
            else {
                result.push_str(rest);
                break;
            };
            result.push_str(&text[cursor..end]);
            cursor = end;
        } else {
            let Some(ch) = rest.chars().next() else { break };
            result.push(ch);
            cursor += ch.len_utf8();
        }
    }
    result
}

fn resolve_attempt_label(request: &ComposeRequest) -> String {
    match &request.mode {
        crate::types::ComposeMode::Profile { kind, name } => format!("{kind:?}:{name}"),
        crate::types::ComposeMode::File { template_path } => to_forward_slash(template_path),
    }
}

fn resolved_template_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("inline")
        .to_owned()
}

fn notify_resolve_error(observer: &mut dyn CompositionObserver, error: &ComposeError) {
    if let ComposeError::Resolve(resolve_error) = error {
        observer.on_resolve_outcome(&ResolveOutcomeEvent {
            resolved_path: None,
            attempted_paths: resolve_error.attempted_paths().to_vec(),
            code: Some(resolve_error.code()),
        });
    }
}

fn notify_include_error(observer: &mut dyn CompositionObserver, error: &ComposeError) {
    if let ComposeError::Include(include_error) = error {
        observer.on_include_outcome(&IncludeOutcomeEvent {
            resolved_files: Vec::new(),
            include_chain: include_error.include_chain().to_vec(),
            code: Some(include_error.code()),
        });
    }
}

fn fail_if_invalid(errors: Vec<crate::Diagnostic>) -> Result<(), ComposeError> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ValidationError::from_diagnostics(errors).into())
    }
}

fn build_render_context(
    state: &mut crate::validation::ValidationState,
    template_path: &Path,
) -> BTreeMap<String, serde_json::Value> {
    crate::validation::inject_builtin_vars(state, template_path);
    state
        .context
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect()
}

fn build_pass_contexts(
    passes: &[Frontmatter],
    pass_configs: &[PassConfig],
    state: &mut crate::validation::ValidationState,
    template_path: &Path,
) -> Vec<(u8, BTreeMap<String, InputValue>)> {
    crate::validation::inject_builtin_vars(state, template_path);
    passes
        .iter()
        .filter(|_| pass_configs.is_empty())
        .map(|pass| (pass.pass_number(), Some(pass.defaults()), None))
        .chain(pass_configs.iter().map(|pass| {
            (
                pass.pass_number,
                passes
                    .iter()
                    .rfind(|frontmatter| frontmatter.pass_number() == pass.pass_number)
                    .map(Frontmatter::defaults),
                Some(&pass.defaults),
            )
        }))
        .map(|(number, defaults, overrides)| {
            (
                number,
                pass_render_context(defaults, &state.context, overrides),
            )
        })
        .collect()
}

fn render_all_with_observer(
    parsed: &ParsedTemplate,
    contexts: &[(u8, BTreeMap<String, InputValue>)],
    template: (&str, Option<&Path>),
    observer: &mut dyn CompositionObserver,
    locate_first_pass: &dyn Fn(crate::RenderError) -> crate::RenderError,
    json_escape_mode: crate::JsonEscapeMode,
    output_options: (Option<OutputFormat>, bool),
) -> Result<PassRenderResult, ComposeError> {
    let (template_name, template_path) = template;
    let (output_format, preserve_crlf) = output_options;
    if contexts.len() != parsed.passes().len() {
        return Err(ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            format!(
                "expected {} render contexts, got {}",
                parsed.passes().len(),
                contexts.len()
            ),
        )
        .into());
    }

    let mut body = parsed.body().to_owned();
    let mut failing_pass = None;
    let mut first_pass = true;
    for (frontmatter, (context_pass_number, variables)) in
        parsed.passes().iter().zip(contexts.iter())
    {
        let header_pass_number = frontmatter.pass_number();
        if *context_pass_number != header_pass_number {
            return Err(ConfigError::new(
                DiagnosticCode::ErrConfigParse,
                format!(
                    "render context pass {context_pass_number} does not match header pass {header_pass_number}"
                ),
            )
            .into());
        }

        let brace_count = usize::from(header_pass_number) + 1;
        let open = "{".repeat(brace_count);
        let close = "}".repeat(brace_count);
        let renderer =
            Renderer::with_delimiters_and_json_escape_mode(&open, &close, json_escape_mode)?
                .preserve_trailing_newline(preserve_crlf);
        let protected_body = protect_higher_braces(&body, brace_count);

        observer.on_pass_start(&PassStartEvent::new(header_pass_number));
        body = renderer
            .render_named(template_name, &protected_body, variables)
            .map_err(|error| {
                // Only the first pass renders the expanded source text; later
                // passes render the previous pass's output.
                if first_pass {
                    locate_first_pass(error)
                } else {
                    error.in_pass_input(header_pass_number, template_path)
                }
            })
            .inspect_err(|error| {
                observer.on_render_outcome(&RenderOutcomeEvent {
                    rendered_bytes: None,
                    code: error.code(),
                });
            })?;
        if failing_pass.is_none()
            && output_format == Some(OutputFormat::Json)
            && check_rendered_output(OutputFormat::Json, Path::new(template_name), &body).is_err()
        {
            failing_pass = Some(header_pass_number);
        }
        observer.on_pass_end(&PassEndEvent::new(header_pass_number));
        first_pass = false;
    }

    Ok(PassRenderResult { body, failing_pass })
}

fn pass_render_context(
    defaults: Option<&BTreeMap<VariableName, InputValue>>,
    variables: &BTreeMap<VariableName, InputValue>,
    overrides: Option<&BTreeMap<VariableName, InputValue>>,
) -> BTreeMap<String, InputValue> {
    defaults
        .into_iter()
        .flatten()
        .chain(variables)
        .chain(overrides.into_iter().flatten())
        .map(|(name, value)| (name.to_string(), value.clone()))
        .collect()
}

struct PassRenderResult {
    body: String,
    failing_pass: Option<u8>,
}

/// Combine rendered content with optional guidance and user-prompt blocks.
#[must_use]
pub fn assemble_output(
    profile_body: &str,
    guidance_block: Option<&str>,
    user_prompt: Option<&str>,
) -> String {
    let mut blocks = vec![profile_body.trim_end().to_owned()];
    if let Some(guidance) = guidance_block.filter(|value| !value.is_empty()) {
        blocks.push(guidance.to_owned());
    }
    if let Some(prompt) = user_prompt.filter(|value| !value.is_empty()) {
        blocks.push(prompt.to_owned());
    }
    blocks.join("\n\n")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use serde_json::json;

    use crate::observer::{
        CompositionObserver, IncludeOutcomeEvent, RenderOutcomeEvent, ResolveAttemptEvent,
        ResolveOutcomeEvent, ValidationOutcomeEvent,
    };
    use crate::types::{ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot};
    use crate::{
        ComposeError, DiagnosticCode, VariableName, VariableSource, compose, compose_with_observer,
    };

    #[test]
    fn higher_braces_inside_quoted_expressions_are_not_protected() {
        let source = "{{ '{{{ b }}}' }}\nC";
        assert_eq!(super::protect_higher_braces(source, 2), source);
        assert_eq!(
            super::protect_higher_braces("{{ value }} {{{ b }}}\nC", 2),
            "{{ value }} {% raw %}{{{ b }}}{% endraw +%}\nC"
        );
    }

    #[derive(Default)]
    struct CapturingObserver {
        attempts: Vec<ResolveAttemptEvent>,
        resolve: Vec<ResolveOutcomeEvent>,
        include: Vec<IncludeOutcomeEvent>,
        validation: Vec<ValidationOutcomeEvent>,
        render: Vec<RenderOutcomeEvent>,
    }

    impl CompositionObserver for CapturingObserver {
        fn on_resolve_attempt(&mut self, event: &ResolveAttemptEvent) {
            self.attempts.push(event.clone());
        }

        fn on_resolve_outcome(&mut self, event: &ResolveOutcomeEvent) {
            self.resolve.push(event.clone());
        }

        fn on_include_outcome(&mut self, event: &IncludeOutcomeEvent) {
            self.include.push(event.clone());
        }

        fn on_validation_outcome(&mut self, event: &ValidationOutcomeEvent) {
            self.validation.push(event.clone());
        }

        fn on_render_outcome(&mut self, event: &RenderOutcomeEvent) {
            self.render.push(event.clone());
        }
    }

    #[test]
    fn compose_renders_and_appends_guidance_and_prompt() {
        let root = temp_root("compose_blocks");
        write_file(
            &root.join("template.md.j2"),
            "---\ndefaults:\n  name: world\n---\nhello {{ name }}",
        );

        let result = compose(&ComposeRequest {
            runtime: None,
            mode: ComposeMode::File {
                template_path: PathBuf::from("template.md.j2"),
            },
            root: ConfiningRoot::new(&root).unwrap(),
            vars_input: BTreeMap::default(),
            vars_env: BTreeMap::default(),
            vars_defaults: BTreeMap::default(),
            guidance_block: Some("guidance".to_owned()),
            user_prompt: Some("prompt".to_owned()),
            policy: ComposePolicy::default(),
        })
        .unwrap();

        assert_eq!(result.rendered_text, "hello world\n\nguidance\n\nprompt");
        assert_eq!(
            result
                .variable_sources
                .get(&VariableName::new("name").unwrap()),
            Some(&VariableSource::FrontmatterDefault)
        );
    }

    #[test]
    fn compose_fails_closed_for_an_unbound_reference_under_error_policy() {
        let root = temp_root("compose_unbound_error");
        write_file(&root.join("template.md.j2"), "hello {{ missing }}");

        let error = compose(&ComposeRequest {
            runtime: None,
            mode: ComposeMode::File {
                template_path: PathBuf::from("template.md.j2"),
            },
            root: ConfiningRoot::new(&root).unwrap(),
            vars_input: BTreeMap::default(),
            vars_env: BTreeMap::default(),
            vars_defaults: BTreeMap::default(),
            guidance_block: None,
            user_prompt: None,
            policy: ComposePolicy {
                unknown_variable_policy: crate::UnknownVariablePolicy::Error,
                ..ComposePolicy::default()
            },
        })
        .unwrap_err();

        assert_eq!(error.code(), Some(DiagnosticCode::ErrValUnboundVariable));
    }

    #[test]
    fn compose_prefers_explicit_input_variable_sources() {
        let root = temp_root("compose_sources");
        write_file(
            &root.join("template.md.j2"),
            "---\ndefaults:\n  name: default\n---\nhello {{ name }}",
        );

        let mut vars_input = BTreeMap::default();
        vars_input.insert(VariableName::new("name").unwrap(), json!("explicit"));

        let result = compose(&ComposeRequest {
            runtime: None,
            mode: ComposeMode::File {
                template_path: PathBuf::from("template.md.j2"),
            },
            root: ConfiningRoot::new(&root).unwrap(),
            vars_input,
            vars_env: BTreeMap::default(),
            vars_defaults: BTreeMap::default(),
            guidance_block: None,
            user_prompt: None,
            policy: ComposePolicy::default(),
        })
        .unwrap();

        assert_eq!(result.rendered_text, "hello explicit");
        assert_eq!(
            result
                .variable_sources
                .get(&VariableName::new("name").unwrap()),
            Some(&VariableSource::ExplicitInput)
        );
    }

    #[test]
    fn compose_injects_builtin_variables_and_keeps_override_precedence() {
        let root = temp_root("compose_builtins");
        write_file(
            &root.join("report.md.j2"),
            "---\ndefaults:\n  HOSTNAME: default-host\n  USERNAME: default-user\n---\n{{ TEMPLATE_NAME }}|{{ HOSTNAME }}|{{ USERNAME }}|{{ RENDER_DATE }}|{{ RENDER_TIMESTAMP }}",
        );

        let mut vars_env = BTreeMap::default();
        vars_env.insert(VariableName::new("HOSTNAME").unwrap(), json!("env-host"));
        let mut vars_input = BTreeMap::default();
        vars_input.insert(VariableName::new("USERNAME").unwrap(), json!("cli-user"));

        let result = compose(&ComposeRequest {
            runtime: None,
            mode: ComposeMode::File {
                template_path: PathBuf::from("report.md.j2"),
            },
            root: ConfiningRoot::new(&root).unwrap(),
            vars_input,
            vars_env,
            vars_defaults: BTreeMap::default(),
            guidance_block: None,
            user_prompt: None,
            policy: ComposePolicy::default(),
        })
        .unwrap();

        let parts = result.rendered_text.split('|').collect::<Vec<_>>();
        assert_eq!(parts[0], "report.md.j2");
        assert_eq!(parts[1], "env-host");
        assert_eq!(parts[2], "cli-user");
        assert_eq!(parts[3].len(), 10);
        assert!(parts[4].contains('T'));
        assert_eq!(
            result
                .variable_sources
                .get(&VariableName::new("HOSTNAME").unwrap()),
            Some(&VariableSource::Environment)
        );
        assert_eq!(
            result
                .variable_sources
                .get(&VariableName::new("USERNAME").unwrap()),
            Some(&VariableSource::ExplicitInput)
        );
    }

    #[test]
    fn compose_without_observer_remains_fully_functional() {
        let root = temp_root("compose_no_observer");
        write_file(
            &root.join("template.md.j2"),
            "---\ndefaults:\n  name: world\n---\nhello {{ name }}",
        );

        let result = compose(&ComposeRequest {
            runtime: None,
            mode: ComposeMode::File {
                template_path: PathBuf::from("template.md.j2"),
            },
            root: ConfiningRoot::new(&root).unwrap(),
            vars_input: BTreeMap::default(),
            vars_env: BTreeMap::default(),
            vars_defaults: BTreeMap::default(),
            guidance_block: None,
            user_prompt: None,
            policy: ComposePolicy::default(),
        })
        .unwrap();

        assert_eq!(result.rendered_text, "hello world");
    }

    #[test]
    fn compose_with_observer_emits_success_outcomes() {
        let root = temp_root("compose_observer_success");
        let template_path = PathBuf::from("nested").join("template.md.j2");
        write_file(
            &root.join(&template_path),
            "---\ndefaults:\n  name: world\n---\nhello {{ name }}",
        );
        let mut observer = CapturingObserver::default();

        let result = compose_with_observer(
            &ComposeRequest {
                runtime: None,
                mode: ComposeMode::File {
                    template_path: template_path.clone(),
                },
                root: ConfiningRoot::new(&root).unwrap(),
                vars_input: BTreeMap::default(),
                vars_env: BTreeMap::default(),
                vars_defaults: BTreeMap::default(),
                guidance_block: None,
                user_prompt: None,
                policy: ComposePolicy::default(),
            },
            &mut observer,
        )
        .unwrap();

        assert_eq!(result.rendered_text, "hello world");
        assert_eq!(observer.attempts.len(), 1);
        assert_eq!(observer.attempts[0].template, "nested/template.md.j2");
        assert_eq!(observer.resolve.len(), 1);
        assert_eq!(observer.include.len(), 1);
        assert_eq!(observer.validation.len(), 1);
        assert_eq!(observer.render.len(), 1);
        assert_eq!(observer.render[0].rendered_bytes, Some("hello world".len()));
    }

    #[test]
    fn compose_with_observer_emits_include_failure() {
        let root = temp_root("compose_observer_include_failure");
        write_file(&root.join("template.md.j2"), "@<missing.md>\n");
        let mut observer = CapturingObserver::default();

        let error = compose_with_observer(
            &ComposeRequest {
                runtime: None,
                mode: ComposeMode::File {
                    template_path: PathBuf::from("template.md.j2"),
                },
                root: ConfiningRoot::new(&root).unwrap(),
                vars_input: BTreeMap::default(),
                vars_env: BTreeMap::default(),
                vars_defaults: BTreeMap::default(),
                guidance_block: None,
                user_prompt: None,
                policy: ComposePolicy::default(),
            },
            &mut observer,
        )
        .unwrap_err();

        assert!(matches!(error, ComposeError::Include(_)));
        assert_eq!(observer.resolve.len(), 1);
        assert_eq!(observer.include.len(), 1);
        assert_eq!(
            observer.include[0].code,
            Some(DiagnosticCode::ErrIncludeNotFound)
        );
        assert!(observer.validation.is_empty());
        assert!(observer.render.is_empty());
    }

    #[test]
    fn compose_with_observer_emits_render_failure() {
        let root = temp_root("compose_observer_render_failure");
        write_file(
            &root.join("template.md.j2"),
            "---\ndefaults:\n  name: world\n---\n{{ broken",
        );
        let mut observer = CapturingObserver::default();

        let error = compose_with_observer(
            &ComposeRequest {
                runtime: None,
                mode: ComposeMode::File {
                    template_path: PathBuf::from("template.md.j2"),
                },
                root: ConfiningRoot::new(&root).unwrap(),
                vars_input: BTreeMap::default(),
                vars_env: BTreeMap::default(),
                vars_defaults: BTreeMap::default(),
                guidance_block: None,
                user_prompt: None,
                policy: ComposePolicy::default(),
            },
            &mut observer,
        )
        .unwrap_err();

        assert!(matches!(error, ComposeError::Render(_)));
        assert_eq!(observer.resolve.len(), 1);
        assert_eq!(observer.include.len(), 1);
        assert_eq!(observer.validation.len(), 1);
        assert_eq!(observer.render.len(), 1);
        assert_eq!(observer.render[0].rendered_bytes, None);
    }

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("sc-compose-{label}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_file(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }
}

#[cfg(test)]
mod pass_context_tests {
    use super::build_pass_contexts;
    use crate::validation::ValidationState;
    use crate::{PassConfig, VariableName, parse_template_document};
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::path::Path;

    #[test]
    fn pass_context_precedence_order_and_omitted_defaults_are_preserved() {
        let parsed = parse_template_document("---\npass: 1\ndefaults: {value: front1, front_only: kept}\n---\n---\npass: 2\ndefaults: {value: front2, front_only: kept}\n---\nbody").unwrap();
        let mut state = ValidationState::default();
        state
            .context
            .insert(VariableName::new("value").unwrap(), json!("state"));
        let configs = [
            PassConfig {
                pass_number: 2,
                defaults: BTreeMap::from([(VariableName::new("value").unwrap(), json!("config"))]),
                ..PassConfig::default()
            },
            PassConfig {
                pass_number: 1,
                ..PassConfig::default()
            },
        ];
        let contexts = build_pass_contexts(
            parsed.passes(),
            &configs,
            &mut state,
            Path::new("template.md.j2"),
        );
        let contexts = serde_json::to_value(contexts).unwrap();
        assert_eq!(contexts[0][0], 2);
        assert_eq!(contexts[1][0], 1);
        assert_eq!(contexts[0][1]["value"], "config");
        assert_eq!(contexts[1][1]["value"], "state");
        assert_eq!(contexts[0][1]["front_only"], "kept");

        let parsed = parse_template_document(
            "---\ndefaults: {value: first}\n---\n---\ndefaults: {value: second}\n---\nbody",
        )
        .unwrap();
        let contexts = build_pass_contexts(
            parsed.passes(),
            &[],
            &mut ValidationState::default(),
            Path::new("template.md.j2"),
        );
        let contexts = serde_json::to_value(contexts).unwrap();
        assert_eq!(contexts[0][1]["value"], "first");
        assert_eq!(contexts[1][1]["value"], "second");
    }
}
