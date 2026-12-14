use std::collections::BTreeMap;
use std::path::Path;

use crate::cli::{LintArgs, Mode, RenderArgs, ResolveArgs, ValidateArgs};
use crate::render_request::{build_request, read_block_pair};
use crate::{CommandError, print_json};
use anyhow::{Context, anyhow};
use sc_composer::to_forward_slash;
use sc_composer::{CompositionObserver, DiagnosticCode};

pub(crate) fn run_named_lint(
    args: &LintArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let root = sc_composer::ConfiningRoot::new(&args.root)
        .with_context(|| format!("failed to canonicalize root {}", args.root.display()))
        .map_err(|error| CommandError::usage_with_code(error, DiagnosticCode::ErrConfigParse))?;
    let policy = sc_composer::ComposePolicy {
        allowed_roots: context
            .settings
            .allowed_roots
            .iter()
            .map(|root| sc_composer::ConfiningRoot::from_path_buf(root.path.clone()))
            .collect(),
        ..sc_composer::ComposePolicy::default()
    };
    let report = sc_composer::lint_templates(&args.templates, &root, &policy)
        .map_err(CommandError::compose)?;
    let exit_status = if report.valid {
        crate::exit_codes::SUCCESS
    } else {
        crate::exit_codes::VALIDATION_OR_RENDER_FAIL
    };
    if context.json {
        print_json(Some(context), &report, report.diagnostics.clone())
            .map_err(CommandError::usage)?;
    } else if report.diagnostics.is_empty() {
        println!("valid (static_only)");
    } else {
        for diagnostic in &report.diagnostics {
            println!("{}", format_diagnostic(diagnostic));
        }
    }
    Ok(exit_status)
}

#[path = "compose_output.rs"]
mod compose_output;
#[path = "compose_render.rs"]
mod compose_render;
#[path = "compose_request.rs"]
mod compose_request;

pub(crate) use compose_output::format_diagnostic;
use compose_output::{emit_single_pass_all_warning, single_pass_all_warning};
pub(crate) use compose_render::execute_render;
use compose_render::execute_render_with_expanded;
use compose_request::preflight_template;

pub(crate) fn run_render(
    args: &RenderArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if args.all {
        let pass_inputs = context.pass_inputs()?;
        let mut request = build_request(
            &args.common,
            read_block_pair(&args.render)?,
            BTreeMap::new(),
            Some(pass_inputs),
        )?;
        context.apply_roots(&mut request);
        let (resolve_result, expanded, root_passes) = preflight_template(&request)?;
        if root_passes.len() <= 1 {
            emit_single_pass_all_warning(observer);
        } else if pass_inputs.len() != root_passes.len() {
            return Err(CommandError::usage_with_code(
                anyhow!(
                    "--all requires exactly {} --pass N groups for this template, got {}",
                    root_passes.len(),
                    pass_inputs.len()
                ),
                DiagnosticCode::ErrConfigParse,
            ));
        }
        return execute_render_with_expanded(
            &request,
            &args.render,
            observer,
            resolve_result,
            expanded,
            if root_passes.len() <= 1 {
                vec![single_pass_all_warning()]
            } else {
                Vec::new()
            },
            context,
        );
    }

    let mut request = build_request(
        &args.common,
        read_block_pair(&args.render)?,
        BTreeMap::new(),
        None,
    )?;
    context.apply_roots(&mut request);
    if args.brace_count.is_some() || args.variable_delimiters.is_some() {
        return compose_render::execute_custom_delimiter_render(&request, args, observer, context);
    }
    compose_render::execute_render(&request, &args.render, observer, context)
}

pub(crate) fn run_resolve(
    args: &ResolveArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if matches!(args.common.mode, Mode::File) {
        return Err(CommandError::usage_with_code(
            anyhow!("resolve is only supported in profile mode"),
            DiagnosticCode::ErrConfigMode,
        ));
    }
    let mut request = build_request(
        &args.common,
        (None, None),
        std::collections::BTreeMap::default(),
        None,
    )?;
    context.apply_roots(&mut request);
    let result = sc_composer::resolve_profile_with_observer(&request, observer)
        .map_err(CommandError::compose)?;
    if context.json {
        let payload = serde_json::json!({
            "resolved_path": to_forward_slash(&result.resolved_path),
            "search_trace": result
                .attempted_paths
                .iter()
                .map(|path| to_forward_slash(path))
                .collect::<Vec<_>>(),
            "found": true,
        });
        print_json(Some(context), payload, Vec::new()).map_err(CommandError::usage)?;
    } else {
        println!("{}", result.resolved_path.display());
        for path in result.attempted_paths {
            println!("searched: {}", path.display());
        }
    }
    Ok(crate::exit_codes::SUCCESS)
}

pub(crate) fn run_validate(
    args: &ValidateArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let request = if args.all {
        let pass_inputs = context.pass_inputs()?;
        let mut request = build_request(
            &args.common,
            (None, None),
            BTreeMap::new(),
            Some(pass_inputs),
        )?;
        context.apply_roots(&mut request);
        let (_, _, root_passes) = preflight_template(&request)?;
        if root_passes.len() <= 1 {
            emit_single_pass_all_warning(observer);
        }
        (request, root_passes.len() <= 1)
    } else {
        (
            build_request(&args.common, (None, None), BTreeMap::default(), None)?,
            false,
        )
    };
    let (mut request, single_pass_fallback) = request;
    if !args.all {
        context.apply_roots(&mut request);
    }
    let mut report =
        sc_composer::validate_with_observer(&request, observer).map_err(CommandError::compose)?;
    if single_pass_fallback {
        report.warnings.push(single_pass_all_warning());
    }
    let lint_diagnostics = if args.lint {
        sc_composer::lint_request(&request).map_err(CommandError::compose)?
    } else {
        Vec::new()
    };
    let lint_failed = lint_diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == sc_composer::DiagnosticSeverity::Error);
    let mut diagnostics = report
        .warnings
        .iter()
        .chain(report.errors.iter())
        .cloned()
        .collect::<Vec<_>>();
    diagnostics.extend(lint_diagnostics);
    if args.check_render {
        return run_checked_validate(
            &request,
            &report.resolve_result.resolved_path,
            observer,
            diagnostics,
            context,
        );
    }
    present_static_validation(&request, &report, diagnostics, lint_failed, context)
}

fn present_static_validation(
    request: &sc_composer::ComposeRequest,
    report: &sc_composer::ValidationReport,
    diagnostics: Vec<sc_composer::Diagnostic>,
    lint_failed: bool,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let render_report = sc_composer::RenderCheckReport::StaticOnly {
        meta: sc_composer::RenderCheckMeta::for_request(
            request,
            &report.resolve_result.resolved_path,
        ),
        diagnostics: diagnostics.clone(),
    };
    if context.json {
        let mut payload = serde_json::to_value(render_report)
            .map_err(|error| CommandError::usage(anyhow!(error)))?;
        payload["valid"] = serde_json::Value::Bool(report.ok);
        print_json(Some(context), payload, diagnostics).map_err(CommandError::usage)?;
    } else if diagnostics.is_empty() {
        println!("valid (static_only)");
    } else {
        for diagnostic in &diagnostics {
            println!("{}", format_diagnostic(diagnostic));
        }
    }
    Ok(if report.ok && !lint_failed {
        crate::exit_codes::SUCCESS
    } else {
        crate::exit_codes::VALIDATION_OR_RENDER_FAIL
    })
}

fn run_checked_validate(
    request: &sc_composer::ComposeRequest,
    resolved_path: &Path,
    observer: &mut dyn CompositionObserver,
    diagnostics: Vec<sc_composer::Diagnostic>,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let report = sc_composer::checked_validate(request, resolved_path, observer, diagnostics);
    present_checked_validation_report(
        &report,
        report.diagnostics().to_vec(),
        context.json,
        context,
    )?;
    Ok(checked_validation_exit_code(&report))
}

/// Present an already-built checked-validation report in the selected CLI format.
fn present_checked_validation_report(
    report: &sc_composer::RenderCheckReport,
    diagnostics: Vec<sc_composer::Diagnostic>,
    json: bool,
    context: &crate::config_context::CommandContext,
) -> Result<(), CommandError> {
    if json {
        let payload = checked_validation_json_payload(report)?;
        print_json(Some(context), payload, diagnostics).map_err(CommandError::usage)?;
    } else {
        print!("{}", checked_validation_text_output(report));
    }
    Ok(())
}

fn checked_validation_json_payload(
    report: &sc_composer::RenderCheckReport,
) -> Result<serde_json::Value, CommandError> {
    let mut payload =
        serde_json::to_value(report).map_err(|error| CommandError::usage(anyhow!(error)))?;
    payload["valid"] = serde_json::Value::Bool(report.permits_emission());
    Ok(payload)
}

fn checked_validation_text_output(report: &sc_composer::RenderCheckReport) -> String {
    let mut output = format!("state: {}\n", report_state(report));
    for diagnostic in report.diagnostics() {
        output.push_str(&format_diagnostic(diagnostic));
        output.push('\n');
    }
    output
}

const fn checked_validation_exit_code(report: &sc_composer::RenderCheckReport) -> i32 {
    if report.permits_emission() {
        crate::exit_codes::SUCCESS
    } else {
        crate::exit_codes::VALIDATION_OR_RENDER_FAIL
    }
}

fn report_state(report: &sc_composer::RenderCheckReport) -> &'static str {
    match report {
        sc_composer::RenderCheckReport::StaticOnly { .. } => "static_only",
        sc_composer::RenderCheckReport::ContractInvalid { .. } => "contract_invalid",
        sc_composer::RenderCheckReport::ContextRequired { .. } => "context_required",
        sc_composer::RenderCheckReport::RenderInvalid { .. } => "render_invalid",
        sc_composer::RenderCheckReport::RenderChecked { .. } => "render_checked",
    }
}

#[cfg(test)]
mod tests {
    use super::{checked_validation_exit_code, checked_validation_json_payload, report_state};
    use serde_json::json;

    #[test]
    fn checked_validation_report_states_preserve_presentation_and_exit_contracts() {
        let meta = sc_composer::RenderCheckMeta::for_template("payload.json.j2");
        let cases = [
            (
                sc_composer::RenderCheckReport::ContractInvalid {
                    meta: meta.clone(),
                    diagnostics: Vec::new(),
                },
                "contract_invalid",
                false,
            ),
            (
                sc_composer::RenderCheckReport::ContextRequired {
                    meta: meta.clone(),
                    diagnostics: Vec::new(),
                },
                "context_required",
                false,
            ),
            (
                sc_composer::RenderCheckReport::RenderInvalid {
                    meta: meta.clone(),
                    diagnostics: Vec::new(),
                },
                "render_invalid",
                false,
            ),
            (
                sc_composer::RenderCheckReport::RenderChecked {
                    meta: meta.clone(),
                    checked_context: "1 explicit caller values (value)".to_owned(),
                    diagnostics: Vec::new(),
                },
                "render_checked",
                true,
            ),
        ];

        for (report, expected_state, expected_valid) in cases {
            assert_eq!(report_state(&report), expected_state);
            let payload = checked_validation_json_payload(&report).unwrap();
            let mut expected_payload = json!({
                "state": expected_state,
                "template": "payload.json.j2",
                "output_format": "json",
                "json_escape_mode": null,
                "diagnostics": [],
                "valid": expected_valid,
            });
            if expected_state == "render_checked" {
                expected_payload["checked_context"] = json!("1 explicit caller values (value)");
            }
            assert_eq!(payload, expected_payload);
            assert_eq!(
                checked_validation_exit_code(&report),
                if expected_valid {
                    crate::exit_codes::SUCCESS
                } else {
                    crate::exit_codes::VALIDATION_OR_RENDER_FAIL
                }
            );
        }
    }
}
