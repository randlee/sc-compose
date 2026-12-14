use anyhow::anyhow;
use sc_composer::{
    ComposeRequest, CompositionObserver, Diagnostic, ExpandedTemplate, ResolveResult,
};

use super::compose_output::emit_render_output;
use crate::cli::{RenderArgs, RenderBehaviorArgs};
use crate::{CommandError, exit_codes};
use sc_composer::context_summary;

pub(crate) fn execute_render(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    execute_render_with_extra_warnings(request, args, observer, Vec::new(), context)
}

pub(super) fn execute_render_with_extra_warnings(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    observer: &mut dyn CompositionObserver,
    extra_warnings: Vec<Diagnostic>,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let result =
        sc_composer::compose_with_observer(request, observer).map_err(CommandError::compose)?;
    finish_render(request, args, &result, extra_warnings, context)
}

pub(super) fn execute_render_with_expanded(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    observer: &mut dyn CompositionObserver,
    resolve_result: ResolveResult,
    expanded: ExpandedTemplate,
    extra_warnings: Vec<Diagnostic>,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let result = sc_composer::compose_with_observer_and_expanded(
        request,
        observer,
        resolve_result,
        expanded,
    )
    .map_err(CommandError::compose)?;
    finish_render(request, args, &result, extra_warnings, context)
}

pub(super) fn execute_custom_delimiter_render(
    request: &ComposeRequest,
    args: &RenderArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let (open, close) = custom_variable_delimiters(args)?;
    let result = sc_composer::compose_with_delimiters(request, &open, &close, observer)
        .map_err(CommandError::compose)?;
    finish_render(request, &args.render, &result, Vec::new(), context)
}

fn finish_render(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    result: &sc_composer::ComposeResult,
    mut warnings: Vec<Diagnostic>,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let (checked_output, render_check) = checked_render_output(request, result, args)?;
    warnings.extend(result.warnings.iter().cloned());
    emit_render_output(
        request,
        args,
        result,
        &checked_output,
        warnings,
        render_check,
        context,
    )?;
    Ok(exit_codes::SUCCESS)
}

fn checked_render_output(
    request: &ComposeRequest,
    result: &sc_composer::ComposeResult,
    args: &RenderBehaviorArgs,
) -> Result<
    (
        sc_composer::CheckedOutput,
        Option<sc_composer::RenderCheckReport>,
    ),
    CommandError,
> {
    let checked = sc_composer::check_composed_output(request, result, args.check_render)
        .map_err(CommandError::render_check)?;
    let should_check =
        args.check_render || checked.meta().output_format() == sc_composer::OutputFormat::Json;
    let report = should_check.then(|| sc_composer::RenderCheckReport::RenderChecked {
        meta: checked.meta().clone(),
        checked_context: context_summary(&result.variable_sources),
        diagnostics: Vec::new(),
    });
    Ok((checked, report))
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
