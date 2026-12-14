use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::anyhow;
use sc_composer::{
    ComposeRequest, CompositionObserver, Diagnostic, DiagnosticCode, DiagnosticSeverity,
    ValidationOutcomeEvent,
};

use crate::cli::RenderBehaviorArgs;
use crate::{CommandError, print_diagnostic_messages, print_json};
use sc_composer::to_forward_slash;

pub(super) fn emit_render_output(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    result: &sc_composer::ComposeResult,
    checked_output: &sc_composer::CheckedOutput,
    warnings: Vec<Diagnostic>,
    render_check: Option<sc_composer::RenderCheckReport>,
    context: &crate::config_context::CommandContext,
) -> Result<(), CommandError> {
    let resolved_path = &result.resolve_result.resolved_path;
    let rendered_text = checked_output.body();
    let add_stdout_newline = !(result.resolved_files.len() > 1
        && request.guidance_block.as_deref().is_none_or(str::is_empty)
        && request.user_prompt.as_deref().is_none_or(str::is_empty)
        && rendered_text.ends_with("\r\n"));
    let output_path: Option<&Path> = args.output.as_deref().or(args.append.as_deref());
    let output = prepare_render_output(
        request,
        args,
        result,
        output_path,
        rendered_text,
        add_stdout_newline,
    )?;
    if context.json {
        emit_render_json(
            args,
            context,
            resolved_path,
            rendered_text,
            render_check,
            &output,
            warnings,
        )?;
    } else if args.dry_run {
        emit_render_dry_run(resolved_path, rendered_text, &output, &warnings);
    } else if output_path.is_none() {
        emit_stdout(checked_output, add_stdout_newline)?;
    }

    Ok(())
}

struct RenderOutputInfo {
    derived_path: PathBuf,
    would_change: bool,
    bytes_written: Option<usize>,
}

fn prepare_render_output(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    result: &sc_composer::ComposeResult,
    output_path: Option<&Path>,
    rendered_text: &str,
    add_stdout_newline: bool,
) -> Result<RenderOutputInfo, CommandError> {
    let derived_path = derived_output_path(request, output_path);
    let selected_output = args
        .dry_run
        .then_some(derived_path.as_path())
        .or(output_path);
    let write_result = sc_composer::write_composed(
        result,
        selected_output,
        sc_composer::WriteOptions {
            dry_run: args.dry_run,
            append: args.append.is_some() && !args.dry_run,
        },
    )
    .map_err(CommandError::write_output)?;
    let bytes_written = if args.dry_run {
        None
    } else if output_path.is_none() {
        // Plain stdout uses println!, so the logical render target includes
        // its trailing newline even though the JSON body does not.
        Some(rendered_text.len() + usize::from(add_stdout_newline))
    } else {
        write_result.bytes_written
    };
    Ok(RenderOutputInfo {
        derived_path,
        would_change: write_result.would_change.unwrap_or(false),
        bytes_written,
    })
}

fn emit_render_json(
    args: &RenderBehaviorArgs,
    context: &crate::config_context::CommandContext,
    resolved_path: &Path,
    rendered_text: &str,
    render_check: Option<sc_composer::RenderCheckReport>,
    output: &RenderOutputInfo,
    warnings: Vec<Diagnostic>,
) -> Result<(), CommandError> {
    let output_path = args.output.as_deref().or(args.append.as_deref());
    let mut payload = if args.dry_run {
        serde_json::json!({
            "would_write": to_forward_slash(&output.derived_path),
            "would_change": output.would_change,
            "template": to_forward_slash(resolved_path),
            "rendered_preview": rendered_text,
        })
    } else if output_path.is_none() {
        serde_json::json!({
            "output_path": "stdout",
            "bytes_written": output.bytes_written.unwrap_or_default(),
            "template": to_forward_slash(resolved_path),
            "body": rendered_text,
        })
    } else {
        serde_json::json!({
            "output_path": output_path.map_or_else(|| "stdout".to_owned(), to_forward_slash),
            "bytes_written": output.bytes_written.unwrap_or_default(),
            "template": to_forward_slash(resolved_path),
        })
    };
    if !args.dry_run && output_path.is_some() && args.append.is_some() {
        payload["appended"] = serde_json::Value::Bool(true);
    }
    add_render_check(&mut payload, render_check)?;
    print_json(Some(context), payload, warnings).map_err(CommandError::usage)
}

fn emit_render_dry_run(
    resolved_path: &Path,
    rendered_text: &str,
    output: &RenderOutputInfo,
    warnings: &[Diagnostic],
) {
    println!("template: {}", resolved_path.display());
    println!("would_write: {}", output.derived_path.display());
    println!("would_change: {}", output.would_change);
    if !warnings.is_empty() {
        println!();
        print_diagnostic_messages(warnings);
    }
    println!();
    println!("{rendered_text}");
}

fn emit_stdout(
    checked_output: &sc_composer::CheckedOutput,
    add_newline: bool,
) -> Result<(), CommandError> {
    let mut stdout = std::io::stdout().lock();
    checked_output
        .emit(&mut stdout)
        .and_then(|()| {
            if add_newline {
                writeln!(stdout)
            } else {
                Ok(())
            }
        })
        .map_err(|error| CommandError::render_write(anyhow!(error)))
}

fn add_render_check(
    payload: &mut serde_json::Value,
    report: Option<sc_composer::RenderCheckReport>,
) -> Result<(), CommandError> {
    if let Some(report) = report {
        payload["render_check"] = serde_json::to_value(report).map_err(|error| {
            CommandError::usage(anyhow!(error).context("failed to serialize render_check"))
        })?;
    }
    Ok(())
}

pub(super) fn emit_single_pass_all_warning(observer: &mut dyn CompositionObserver) {
    observer.on_validation_outcome(&ValidationOutcomeEvent {
        warnings: vec![single_pass_all_warning()],
        errors: Vec::new(),
    });
}

pub(super) fn single_pass_all_warning() -> Diagnostic {
    Diagnostic::new(
        DiagnosticSeverity::Warning,
        DiagnosticCode::WarnConfigSinglePassAllFallback,
        "--all requested for a template without stacked headers; proceeding in single-pass mode",
    )
}

pub(crate) fn format_diagnostic(diagnostic: &Diagnostic) -> String {
    let severity = diagnostic.severity.to_string();
    let location =
        diagnostic
            .path
            .as_ref()
            .map(|path| match (diagnostic.line, diagnostic.column) {
                (Some(line), Some(column)) => format!("{}:{line}:{column}", path.display()),
                _ => path.display().to_string(),
            });
    match location {
        Some(location) => format!(
            "[{severity}] {}: {} ({location})",
            diagnostic.code.as_str(),
            diagnostic.message
        ),
        None => format!(
            "[{severity}] {}: {}",
            diagnostic.code.as_str(),
            diagnostic.message
        ),
    }
}

fn derived_output_path(request: &ComposeRequest, explicit: Option<&Path>) -> PathBuf {
    let id =
        if explicit.is_none() && matches!(request.mode, sc_composer::ComposeMode::Profile { .. }) {
            ulid::Ulid::generate().to_string()
        } else {
            String::new()
        };
    sc_composer::derived_output_path(request, explicit, &id)
}
