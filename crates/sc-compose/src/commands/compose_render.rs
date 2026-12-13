use std::collections::BTreeMap;
use std::path::Path;

use anyhow::anyhow;
use sc_composer::{
    ComposeRequest, CompositionObserver, Diagnostic, ExpandedTemplate, ResolveResult,
};

use super::compose_output::emit_render_output;
use super::context_summary;
use crate::cli::{RenderArgs, RenderBehaviorArgs};
use crate::{CommandError, exit_codes};

pub(crate) fn execute_render(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    observer: &mut dyn CompositionObserver,
) -> Result<i32, CommandError> {
    let result =
        sc_composer::compose_with_observer(request, observer).map_err(CommandError::compose)?;
    finish_render(request, args, result, Vec::new())
}

pub(super) fn execute_render_with_expanded(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    observer: &mut dyn CompositionObserver,
    resolve_result: ResolveResult,
    expanded: ExpandedTemplate,
    extra_warnings: Vec<Diagnostic>,
) -> Result<i32, CommandError> {
    let resolved_path = resolve_result.resolved_path.clone();
    let result = sc_composer::compose_with_observer_and_expanded(
        request,
        observer,
        resolve_result,
        expanded,
    )
    .map_err(|error| {
        let mut error = CommandError::compose(error);
        for diagnostic in &mut error.diagnostics {
            if diagnostic.path.is_none()
                && diagnostic.code == sc_composer::DiagnosticCode::ErrRenderRaised
                && diagnostic.message.contains("of the pass ")
            {
                diagnostic.path = Some(resolved_path.clone());
            }
        }
        error
    })?;
    finish_render(request, args, result, extra_warnings)
}

fn finish_render(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    result: sc_composer::ComposeResult,
    mut extra_warnings: Vec<Diagnostic>,
) -> Result<i32, CommandError> {
    extra_warnings.extend(result.warnings);
    let (checked_output, render_check) = checked_render_output(
        request,
        &result.resolve_result.resolved_path,
        &result.rendered_text,
        args,
        result.failing_pass,
        &result.variable_sources,
    )?;
    emit_render_output(
        request,
        args,
        &result.resolve_result.resolved_path,
        &checked_output,
        extra_warnings,
        render_check,
        result.resolved_files.len() > 1,
    )?;

    Ok(exit_codes::SUCCESS)
}

pub(super) fn execute_custom_delimiter_render(
    request: &ComposeRequest,
    args: &RenderArgs,
    observer: &mut dyn CompositionObserver,
) -> Result<i32, CommandError> {
    let (open, close) = custom_variable_delimiters(args)?;
    let result =
        sc_composer::compose_with_observer_and_delimiters(request, observer, Some((&open, &close)))
            .map_err(CommandError::compose)?;
    finish_render(request, &args.render, result, Vec::new())
}

fn checked_render_output(
    request: &sc_composer::ComposeRequest,
    resolved_path: &Path,
    rendered_text: &str,
    args: &RenderBehaviorArgs,
    actual_failing_pass: Option<u8>,
    variable_sources: &BTreeMap<sc_composer::VariableName, sc_composer::VariableSource>,
) -> Result<
    (
        sc_composer::CheckedOutput,
        Option<sc_composer::RenderCheckReport>,
    ),
    CommandError,
> {
    let meta = sc_composer::RenderCheckMeta::for_request(request, resolved_path);
    let should_check = args.check_render || meta.output_format() == sc_composer::OutputFormat::Json;
    if !should_check {
        let checked = sc_composer::check_rendered_output(
            sc_composer::OutputFormat::Text,
            resolved_path,
            rendered_text,
        )
        .map_err(|error| {
            CommandError::render_check(error.with_failing_pass(actual_failing_pass))
        })?;
        return Ok((checked, None));
    }
    let checked = sc_composer::check_rendered_output_with_meta(meta.clone(), rendered_text)
        .map_err(|error| {
            CommandError::render_check(error.with_failing_pass(actual_failing_pass))
        })?;
    let report = sc_composer::RenderCheckReport::RenderChecked {
        meta,
        checked_context: context_summary(variable_sources),
        diagnostics: Vec::new(),
    };
    Ok((checked, Some(report)))
}

fn custom_variable_delimiters(args: &RenderArgs) -> Result<(String, String), CommandError> {
    if let Some(brace_count) = args.brace_count {
        let brace_count = usize::from(brace_count);
        return Ok(("{".repeat(brace_count), "}".repeat(brace_count)));
    }

    let delimiters = args.variable_delimiters.clone().ok_or_else(|| {
        CommandError::usage_with_code(
            anyhow!(
                "--brace-count or --variable-delimiters is required for custom delimiter rendering"
            ),
            sc_composer::DiagnosticCode::ErrConfigParse,
        )
    })?;
    Ok((delimiters[0].clone(), delimiters[1].clone()))
}
