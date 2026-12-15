use crate::CommandError;
use crate::cli::{LintArgs, Mode, RenderArgs, ResolveArgs, ValidateArgs};
use crate::commands::{emit, emit_with};
use crate::render_request::{RequestBlocks, build_request, build_root, read_block_pair};
use anyhow::anyhow;
use sc_composer::to_forward_slash;
use sc_composer::{CompositionObserver, DiagnosticCode};

pub(crate) fn run_lint(
    args: &LintArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let policy = sc_composer::ComposePolicy {
        allowed_roots: context.confining_roots(),
        ..sc_composer::ComposePolicy::default()
    };
    let root = if args.templates.is_empty() {
        sc_composer::ConfiningRoot::from_path_buf(args.root.clone())
    } else {
        build_root(&args.root)?
    };
    let report =
        sc_composer::lint(&args.templates, &root, &policy).map_err(CommandError::compose)?;
    let exit = match &report {
        sc_composer::LintReport::Named(named) => validation_exit(named.valid),
        sc_composer::LintReport::Repository(repository) => repository.exit_status,
    };
    emit(
        context,
        &report,
        report.diagnostics(),
        exit,
        || match &report {
            sc_composer::LintReport::Named(named) => {
                if named.diagnostics.is_empty() {
                    print_static_valid()
                } else {
                    print_diagnostics(&named.diagnostics)
                }
            }
            sc_composer::LintReport::Repository(repository) => {
                let outcome = match repository.outcome {
                    sc_composer::RepositoryLintOutcome::Passed => "Pass",
                    sc_composer::RepositoryLintOutcome::Failed => "Failed",
                    sc_composer::RepositoryLintOutcome::ConfigError => "ConfigError",
                };
                crate::checked_println!(
                    "template-contracts: {outcome} ({} findings; report {})",
                    repository.findings_count,
                    repository.report
                );
                Ok(())
            }
        },
    )
}

#[path = "compose_output.rs"]
mod compose_output;

pub(crate) use compose_output::execute_render;
pub(crate) use compose_output::format_diagnostic;

pub(crate) fn run_render(
    args: &RenderArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let passes = args.all.then_some(context.passes.as_slice());
    let (mut request, policy) =
        build_request(&args.common, read_block_pair(&args.render)?, passes)?;
    context.apply_roots(&mut request);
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
    let result = if args.all {
        sc_composer::compose_multi_pass(&request, &policy, observer)
    } else if let Some((open, close)) = delimiters {
        sc_composer::compose_with_delimiters(&request, &open, &close, observer)
    } else {
        sc_composer::compose_with_observer(&request, observer)
    }
    .map_err(CommandError::compose)?;
    compose_output::finish_render(&request, &args.render, &result, context)
}

pub(crate) fn run_resolve(
    args: &ResolveArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if matches!(args.common.mode, Mode::File) {
        return Err(CommandError::coded(
            anyhow!("resolve is only supported in profile mode"),
            DiagnosticCode::ErrConfigMode,
        ));
    }
    let (mut request, _) = build_request(&args.common, RequestBlocks::default(), None)?;
    context.apply_roots(&mut request);
    let result = sc_composer::resolve_profile_with_observer(&request, observer)
        .map_err(CommandError::compose)?;
    let payload = serde_json::json!({
        "resolved_path": to_forward_slash(&result.resolved_path),
        "search_trace": sc_composer::to_forward_slash_all(&result.attempted_paths),
        "found": true,
    });
    emit(context, &payload, &[], crate::exit_codes::SUCCESS, || {
        crate::checked_println!("{}", result.resolved_path.display());
        for path in result.attempted_paths {
            crate::checked_println!("searched: {}", path.display());
        }
        Ok(())
    })
}

pub(crate) fn run_validate(
    args: &ValidateArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let pass_inputs = args.all.then_some(context.passes.as_slice());
    let (mut request, policy) = build_request(&args.common, RequestBlocks::default(), pass_inputs)?;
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
            request = policy
                .bind_resolved(&request, observer)
                .map_err(CommandError::compose)?;
        }
        let checked =
            sc_composer::checked_validate_report(&request, &report, observer, lint_diagnostics)
                .map_err(CommandError::compose)?;
        return emit_with(
            context,
            || report_payload(&checked, checked.permits_emission()),
            checked.diagnostics(),
            validation_exit(checked.permits_emission()),
            || {
                crate::checked_print!("{}", checked_validation_text_output(&checked));
                Ok(())
            },
        );
    }
    let mut diagnostics = report
        .warnings
        .iter()
        .chain(report.errors.iter())
        .cloned()
        .collect::<Vec<_>>();
    diagnostics.extend(lint_diagnostics);
    present_static_validation(&request, &report, &diagnostics, lint_failed, context)
}

fn present_static_validation(
    request: &sc_composer::ComposeRequest,
    report: &sc_composer::ValidationReport,
    diagnostics: &[sc_composer::Diagnostic],
    lint_failed: bool,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let render_report = sc_composer::RenderCheckReport::StaticOnly {
        meta: sc_composer::RenderCheckMeta::for_request(
            request,
            &report.resolve_result.resolved_path,
        )?,
        diagnostics: diagnostics.to_vec(),
    };
    emit_with(
        context,
        || report_payload(&render_report, report.ok),
        diagnostics,
        validation_exit(report.ok && !lint_failed),
        || {
            if diagnostics.is_empty() {
                print_static_valid()
            } else {
                print_diagnostics(diagnostics)
            }
        },
    )
}

const fn validation_exit(ok: bool) -> i32 {
    if ok {
        crate::exit_codes::SUCCESS
    } else {
        crate::exit_codes::VALIDATION_OR_RENDER_FAIL
    }
}

fn print_static_valid() -> Result<(), CommandError> {
    crate::checked_println!("valid (static_only)");
    Ok(())
}

fn print_diagnostics(diagnostics: &[sc_composer::Diagnostic]) -> Result<(), CommandError> {
    for diagnostic in diagnostics {
        crate::checked_println!("{}", format_diagnostic(diagnostic));
    }
    Ok(())
}

fn report_payload(
    report: &sc_composer::RenderCheckReport,
    valid: bool,
) -> Result<serde_json::Value, CommandError> {
    let mut payload =
        serde_json::to_value(report).map_err(|error| CommandError::usage(anyhow!(error)))?;
    payload["valid"] = serde_json::Value::Bool(valid);
    Ok(payload)
}

fn checked_validation_text_output(report: &sc_composer::RenderCheckReport) -> String {
    let mut output = format!("state: {}\n", report.state());
    for diagnostic in report.diagnostics() {
        output.push_str(&format_diagnostic(diagnostic));
        output.push('\n');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{report_payload, validation_exit};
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
        super::report_payload(&report, report.permits_emission()).unwrap_err();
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
            assert_eq!(report.state(), expected_state);
            let payload = report_payload(&report, report.permits_emission()).unwrap();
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
                validation_exit(report.permits_emission()),
                if expected_valid {
                    crate::exit_codes::SUCCESS
                } else {
                    crate::exit_codes::VALIDATION_OR_RENDER_FAIL
                }
            );
        }
    }
}
