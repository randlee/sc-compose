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
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    execute_render_with_extra_warnings(request, args, observer, Vec::new(), context)
}

pub(super) fn execute_render_with_extra_warnings(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    observer: &mut dyn CompositionObserver,
    mut extra_warnings: Vec<Diagnostic>,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let result =
        sc_composer::compose_with_observer(request, observer).map_err(CommandError::compose)?;
    let (checked_output, render_check) = checked_render_output(request, &result, args)?;
    extra_warnings.extend(result.warnings);
    if args.json {
        extra_warnings.extend(context.diagnostics.iter().cloned());
    }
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

pub(super) fn execute_render_with_expanded(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    observer: &mut dyn CompositionObserver,
    resolve_result: ResolveResult,
    expanded: ExpandedTemplate,
    mut extra_warnings: Vec<Diagnostic>,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let result = sc_composer::compose_with_observer_and_expanded(
        request,
        observer,
        resolve_result,
        expanded,
    )
    .map_err(CommandError::compose)?;
    let (checked_output, render_check) = checked_render_output(request, &result, args)?;
    extra_warnings.extend(result.warnings);
    if args.json {
        extra_warnings.extend(context.diagnostics.iter().cloned());
    }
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
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let (open, close) = custom_variable_delimiters(args)?;
    let result = sc_composer::compose_with_delimiters(request, &open, &close, observer)
        .map_err(CommandError::compose)?;
    let (checked_output, render_check) = checked_render_output(request, &result, &args.render)?;
    let mut warnings = result.warnings;
    if args.render.json {
        warnings.extend(context.diagnostics.iter().cloned());
    }
    emit_render_output(
        request,
        &args.render,
        &result.resolve_result.resolved_path,
        &checked_output,
        warnings,
        render_check,
        result.resolved_files.len() > 1,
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
