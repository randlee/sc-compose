use std::collections::BTreeMap;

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
        allowed_roots: context.confining_roots(),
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
        print_json(Some(context), &report, report.diagnostics.clone())?;
    } else if report.diagnostics.is_empty() {
        crate::checked_println!("valid (static_only)");
    } else {
        for diagnostic in &report.diagnostics {
            crate::checked_println!("{}", format_diagnostic(diagnostic));
        }
    }
    Ok(exit_status)
}

#[path = "compose_output.rs"]
mod compose_output;
#[path = "compose_render.rs"]
mod compose_render;

pub(crate) use compose_output::format_diagnostic;
pub(crate) use compose_render::execute_render;

pub(crate) fn run_render(
    args: &RenderArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let passes = args.all.then(|| context.pass_inputs()).transpose()?;
    let (mut request, policy) = build_request(
        &args.common,
        read_block_pair(&args.render)?,
        BTreeMap::new(),
        passes,
    )?;
    context.apply_roots(&mut request);
    if args.all {
        return compose_render::execute_multi_pass_render(
            &request,
            &policy,
            &args.render,
            observer,
            context,
        );
    }
    let delimiters = args
        .brace_count
        .map(|count| {
            (
                "{".repeat(usize::from(count)),
                "}".repeat(usize::from(count)),
            )
        })
        .or_else(|| {
            args.variable_delimiters
                .as_ref()
                .map(|pair| (pair[0].clone(), pair[1].clone()))
        });
    if let Some((open, close)) = delimiters {
        return compose_render::execute_custom_delimiter_render(
            &request,
            &args.render,
            &open,
            &close,
            observer,
            context,
        );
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
    let (mut request, _) = build_request(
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
        print_json(Some(context), payload, Vec::new())?;
    } else {
        crate::checked_println!("{}", result.resolved_path.display());
        for path in result.attempted_paths {
            crate::checked_println!("searched: {}", path.display());
        }
    }
    Ok(crate::exit_codes::SUCCESS)
}

pub(crate) fn run_validate(
    args: &ValidateArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let pass_inputs = args.all.then(|| context.pass_inputs()).transpose()?;
    let (mut request, policy) =
        build_request(&args.common, (None, None), BTreeMap::new(), pass_inputs)?;
    context.apply_roots(&mut request);
    let report = if args.all {
        sc_composer::validate_multi_pass(&request, &policy, observer)
    } else {
        sc_composer::validate_with_observer(&request, observer)
    }
    .map_err(CommandError::compose)?;
    let lint_diagnostics = if args.lint {
        sc_composer::lint_request(&request).map_err(CommandError::compose)?
    } else {
        Vec::new()
    };
    let lint_failed = lint_diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == sc_composer::DiagnosticSeverity::Error);
    if args.check_render {
        if args.all {
            request = policy.bind(&request, &[]).map_err(CommandError::compose)?;
        }
        return run_checked_validate(&request, &report, observer, lint_diagnostics, context);
    }
    let mut diagnostics = report
        .warnings
        .iter()
        .chain(report.errors.iter())
        .cloned()
        .collect::<Vec<_>>();
    diagnostics.extend(lint_diagnostics);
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
        )?,
        diagnostics: diagnostics.clone(),
    };
    if context.json {
        let mut payload = serde_json::to_value(render_report)
            .map_err(|error| CommandError::usage(anyhow!(error)))?;
        payload["valid"] = serde_json::Value::Bool(report.ok);
        print_json(Some(context), payload, diagnostics)?;
    } else if diagnostics.is_empty() {
        crate::checked_println!("valid (static_only)");
    } else {
        for diagnostic in &diagnostics {
            crate::checked_println!("{}", format_diagnostic(diagnostic));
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
    validation: &sc_composer::ValidationReport,
    observer: &mut dyn CompositionObserver,
    diagnostics: Vec<sc_composer::Diagnostic>,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let report = sc_composer::checked_validate_report(request, validation, observer, diagnostics)
        .map_err(CommandError::compose)?;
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
        print_json(Some(context), payload, diagnostics)?;
    } else {
        crate::checked_print!("{}", checked_validation_text_output(report));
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

    #[cfg(unix)]
    #[test]
    fn checked_validation_text_accepts_native_path_metadata() {
        use std::os::unix::ffi::OsStringExt as _;
        let path =
            std::path::PathBuf::from(std::ffi::OsString::from_vec(b"template-\xff.j2".to_vec()));
        let report = sc_composer::RenderCheckReport::StaticOnly {
            meta: sc_composer::RenderCheckMeta::for_template(path),
            diagnostics: Vec::new(),
        };
        super::checked_validation_json_payload(&report).unwrap_err();
        assert_eq!(
            super::checked_validation_text_output(&report),
            "state: static_only\n"
        );
    }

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
