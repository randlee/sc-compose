use std::io::Write;
use std::path::{Path, PathBuf};

use sc_composer::{ComposeRequest, CompositionObserver, Diagnostic};

use crate::cli::RenderBehaviorArgs;
use crate::commands::emit_with;
use crate::{CommandError, print_diagnostic_messages};
use sc_composer::to_forward_slash;

pub(crate) fn execute_render(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let result = sc_composer::compose_with_observer(request, observer)?;
    finish_render(request, args, &result, context)
}

pub(super) fn finish_render(
    request: &ComposeRequest,
    args: &RenderBehaviorArgs,
    result: &sc_composer::ComposeResult,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let checked = sc_composer::check_composed_output(request, result, args.check_render)?;
    let should_check =
        args.check_render || checked.meta().output_format() == sc_composer::OutputFormat::Json;
    let report = should_check.then(|| sc_composer::RenderCheckReport::RenderChecked {
        meta: checked.meta().clone(),
        checked_context: sc_composer::context_summary(&result.variable_sources),
        diagnostics: Vec::new(),
    });
    let warnings = &result.warnings;
    let resolved_path = &result.resolve_result.resolved_path;
    let rendered_text = checked.body();
    let add_stdout_newline = !(result.resolved_files.len() > 1
        && request.guidance_block.as_deref().is_none_or(str::is_empty)
        && request.user_prompt.as_deref().is_none_or(str::is_empty)
        && rendered_text.ends_with("\r\n"));
    let output_path = args.output_path();
    let output = prepare_render_output(
        request,
        args,
        result,
        output_path,
        rendered_text,
        add_stdout_newline,
    )?;
    emit_with(
        context,
        || {
            render_json_payload(
                args,
                output_path,
                resolved_path,
                rendered_text,
                report,
                &output,
            )
        },
        warnings,
        crate::exit_codes::SUCCESS,
        || {
            if args.dry_run {
                emit_render_dry_run(resolved_path, rendered_text, &output, warnings)?;
            } else if output_path.is_none() {
                emit_stdout(&checked, add_stdout_newline)?;
            }
            Ok(())
        },
    )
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
    )?;
    let bytes_written = if args.dry_run {
        None
    } else if output_path.is_none() {
        // Plain stdout is written with a trailing newline, so the logical render target includes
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

fn render_json_payload(
    args: &RenderBehaviorArgs,
    output_path: Option<&Path>,
    resolved_path: &Path,
    rendered_text: &str,
    render_check: Option<sc_composer::RenderCheckReport>,
    output: &RenderOutputInfo,
) -> Result<serde_json::Value, CommandError> {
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
    Ok(payload)
}

fn emit_render_dry_run(
    resolved_path: &Path,
    rendered_text: &str,
    output: &RenderOutputInfo,
    warnings: &[Diagnostic],
) -> Result<(), CommandError> {
    crate::checked_println!("template: {}", resolved_path.display());
    crate::checked_println!("would_write: {}", output.derived_path.display());
    crate::checked_println!("would_change: {}", output.would_change);
    if !warnings.is_empty() {
        crate::checked_println!();
        print_diagnostic_messages(warnings)?;
    }
    crate::checked_println!();
    crate::checked_println!("{rendered_text}");
    Ok(())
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
        .and_then(|()| stdout.flush())
        .map_err(|error| {
            CommandError::stdout_write(
                sc_composer::codes::err_render_write("failed to write stdout").with_source(error),
            )
        })
}

fn add_render_check(
    payload: &mut serde_json::Value,
    report: Option<sc_composer::RenderCheckReport>,
) -> Result<(), CommandError> {
    if let Some(report) = report {
        payload["render_check"] = serde_json::to_value(report).map_err(|error| {
            CommandError::with_exit(
                sc_error::Error::internal("failed to serialize render_check").with_source(error),
                crate::exit_codes::USAGE_FAIL,
            )
        })?;
    }
    Ok(())
}

pub(crate) fn format_diagnostic(diagnostic: &Diagnostic) -> String {
    format!("[{}] {diagnostic}", diagnostic.severity)
}

/// A diagnostic as `--json` carries it: its line, a `caused by:` line per cause, a `recovery:`
/// line per hint.
pub(crate) fn diagnostic_text(diagnostic: &Diagnostic) -> String {
    let causes = diagnostic.cause.iter().flatten();
    let hints = diagnostic.hints.iter().flatten();
    std::iter::once(format_diagnostic(diagnostic))
        .chain(causes.map(|cause| format!("caused by: {cause}")))
        .chain(hints.map(|hint| format!("recovery: {}", sc_composer::escape_human_text(hint))))
        .collect::<Vec<_>>()
        .join("\n")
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

#[cfg(test)]
mod diagnostic_text_tests {
    #[test]
    fn diagnostic_text_adds_cause_and_hint_lines() {
        let mut diagnostic = sc_composer::Diagnostic::new(
            sc_composer::DiagnosticSeverity::Error,
            sc_composer::codes::ERR_INCLUDE_NOT_FOUND,
            "m",
        );
        diagnostic.cause = Some(vec!["why".into()]);
        assert_eq!(
            super::diagnostic_text(&diagnostic),
            "[error] ERR_INCLUDE_NOT_FOUND: m\ncaused by: why\nrecovery: Check the include path and that the included file exists."
        );

        diagnostic.cause = None;
        diagnostic.hints = None;
        assert_eq!(
            super::diagnostic_text(&diagnostic),
            super::format_diagnostic(&diagnostic)
        );
    }

    #[test]
    fn text_includes_severity_code_message_path_and_chain() {
        let diagnostic = sc_composer::Diagnostic::new(
            sc_composer::DiagnosticSeverity::Error,
            sc_composer::codes::ERR_INCLUDE_NOT_FOUND,
            "missing include",
        )
        .with_path("child.j2")
        .with_location(3, 7)
        .with_include_chain(vec!["root.j2".into(), "child.j2".into()]);
        assert_eq!(
            super::format_diagnostic(&diagnostic),
            "[error] ERR_INCLUDE_NOT_FOUND: missing include | location=child.j2:3:7 | include_chain=root.j2 -> child.j2"
        );
    }
}
