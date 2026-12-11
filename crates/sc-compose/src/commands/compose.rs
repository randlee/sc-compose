use std::collections::BTreeMap;
use std::path::Path;

use crate::cli::{Mode, RenderArgs, ResolveArgs, ValidateArgs};
use crate::commands::template_lint::lint_request;
use crate::path_utils::to_forward_slash;
use crate::render_request::build_request;
use crate::{CommandError, print_json};
use anyhow::anyhow;
use sc_composer::{CompositionObserver, DiagnosticCode};

#[path = "compose_output.rs"]
mod compose_output;
#[path = "compose_render.rs"]
mod compose_render;
#[path = "compose_request.rs"]
mod compose_request;

use compose_output::{emit_single_pass_all_warning, format_diagnostic, single_pass_all_warning};
pub(crate) use compose_render::execute_render;
use compose_render::execute_render_with_expanded;
use compose_request::{
    build_multi_pass_render_request, build_render_request, build_validate_request,
    parse_pass_input_groups, preflight_template,
};

pub(crate) fn run_render(
    args: &RenderArgs,
    observer: &mut dyn CompositionObserver,
) -> Result<i32, CommandError> {
    if args.all {
        let pass_inputs = parse_pass_input_groups("render")?;
        let request = build_multi_pass_render_request(args, &pass_inputs)?;
        let (resolve_result, expanded, root_passes) = preflight_template(&request)?;
        if root_passes.len() <= 1 {
            emit_single_pass_all_warning(observer);
            return compose_render::execute_render_with_expanded(
                &request,
                &args.render,
                observer,
                resolve_result,
                expanded,
                vec![single_pass_all_warning()],
            );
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
            Vec::new(),
        );
    }

    if args.brace_count.is_some() || args.variable_delimiters.is_some() {
        let request = build_render_request(args)?;
        return compose_render::execute_custom_delimiter_render(&request, args, observer);
    }

    let request = build_render_request(args)?;
    compose_render::execute_render(&request, &args.render, observer)
}

pub(crate) fn run_resolve(
    args: &ResolveArgs,
    observer: &mut dyn CompositionObserver,
) -> Result<i32, CommandError> {
    if matches!(args.common.mode, Mode::File) {
        return Err(CommandError::usage_with_code(
            anyhow!("resolve is only supported in profile mode"),
            DiagnosticCode::ErrConfigMode,
        ));
    }
    let request = build_request(
        &args.common,
        (None, None),
        std::collections::BTreeMap::default(),
    )?;
    let result = sc_composer::resolve_profile_with_observer(&request, observer)
        .map_err(CommandError::compose)?;
    if args.json {
        let payload = serde_json::json!({
            "resolved_path": to_forward_slash(&result.resolved_path),
            "search_trace": result
                .attempted_paths
                .iter()
                .map(|path| to_forward_slash(path))
                .collect::<Vec<_>>(),
            "found": true,
        });
        print_json(payload, Vec::new()).map_err(CommandError::usage)?;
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
) -> Result<i32, CommandError> {
    let request = if args.all {
        let pass_inputs = parse_pass_input_groups("validate")?;
        let request = build_validate_request(args, &pass_inputs)?;
        let (_, _, root_passes) = preflight_template(&request)?;
        if root_passes.len() <= 1 {
            emit_single_pass_all_warning(observer);
        }
        (request, root_passes.len() <= 1)
    } else {
        (
            build_request(&args.common, (None, None), BTreeMap::default())?,
            false,
        )
    };
    let (request, single_pass_fallback) = request;
    let (mut report, expanded) =
        sc_composer::validate_with_observer_and_delimiters_with_expansion(&request, observer, None)
            .map_err(CommandError::compose)?;
    let frontmatter = frontmatter_json(&expanded, &report.resolve_result.resolved_path, args.json)?;
    if single_pass_fallback {
        report.warnings.push(single_pass_all_warning());
    }
    let lint_diagnostics = if args.lint {
        lint_request(&request)?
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
            args,
            observer,
            diagnostics,
            frontmatter,
        );
    }
    let render_report = sc_composer::RenderCheckReport::StaticOnly {
        meta: sc_composer::RenderCheckMeta::for_request(
            &request,
            &report.resolve_result.resolved_path,
        ),
        diagnostics: diagnostics.clone(),
    };
    if args.json {
        let mut payload = serde_json::to_value(render_report)
            .map_err(|error| CommandError::usage(anyhow!(error)))?;
        payload["valid"] = serde_json::Value::Bool(report.ok);
        payload["frontmatter"] = frontmatter;
        print_json(payload, diagnostics).map_err(CommandError::usage)?;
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

/// Serialize normalized root headers from the expansion used for validation.
fn frontmatter_json(
    expanded: &sc_composer::ExpandedTemplate,
    root: &Path,
    json: bool,
) -> Result<serde_json::Value, CommandError> {
    #[derive(serde::Serialize)]
    struct Header<'a> {
        pass: u8,
        required_variables: &'a [sc_composer::VariableName],
        variables: BTreeMap<&'a sc_composer::VariableName, BTreeMap<&'static str, bool>>,
        defaults: &'a BTreeMap<sc_composer::VariableName, sc_composer::InputValue>,
        metadata: BTreeMap<&'a str, serde_json::Value>,
        json_escape_mode: Option<sc_composer::JsonEscapeMode>,
    }

    if !json {
        return Ok(serde_json::Value::Null);
    }
    let passes = expanded
        .frontmatters
        .iter()
        .find_map(|(path, passes)| (path == root).then_some(passes.as_slice()))
        .unwrap_or_default();

    let headers = passes
        .iter()
        .map(|pass| {
            let metadata = pass
                .metadata()
                .iter()
                .map(|(key, value)| {
                    value
                        .to_json_value()
                        .map(|value| (key.as_str(), value))
                        .map_err(|error| {
                            CommandError::usage_with_code(
                                anyhow!(error),
                                DiagnosticCode::ErrConfigParse,
                            )
                        })
                })
                .collect::<Result<BTreeMap<_, _>, _>>()?;
            Ok(Header {
                pass: pass.pass_number(),
                required_variables: pass.required_variables(),
                variables: pass
                    .declared_variables()
                    .iter()
                    .map(|name| {
                        (
                            name,
                            BTreeMap::from([(
                                "required",
                                pass.required_variables().contains(name),
                            )]),
                        )
                    })
                    .collect(),
                defaults: pass.defaults(),
                metadata,
                json_escape_mode: pass.json_escape_mode(),
            })
        })
        .collect::<Result<Vec<_>, CommandError>>()?;
    serde_json::to_value(headers).map_err(|error| CommandError::usage(anyhow!(error)))
}

fn run_checked_validate(
    request: &sc_composer::ComposeRequest,
    resolved_path: &Path,
    args: &ValidateArgs,
    observer: &mut dyn CompositionObserver,
    mut diagnostics: Vec<sc_composer::Diagnostic>,
    frontmatter: serde_json::Value,
) -> Result<i32, CommandError> {
    let meta = sc_composer::RenderCheckMeta::for_request(request, resolved_path);
    let report = match sc_composer::compose_with_observer(request, observer) {
        Ok(result) => {
            let checked =
                sc_composer::check_rendered_output_with_meta(meta.clone(), &result.rendered_text)
                    .map_err(|error| {
                        let annotated = error.clone().with_failing_pass(result.failing_pass);
                        diagnostics.extend(annotated.diagnostics.clone());
                        annotated
                    });
            match checked {
                Ok(_) => build_render_check_report(
                    meta,
                    RenderCheckState::RenderChecked {
                        checked_context: context_summary(&result.variable_sources),
                    },
                    diagnostics.clone(),
                ),
                Err(_) => build_render_check_report(
                    meta,
                    RenderCheckState::RenderInvalid,
                    diagnostics.clone(),
                ),
            }
        }
        Err(error) => {
            let command_error = CommandError::compose(error);
            diagnostics.extend(command_error.diagnostics.clone());
            let context_required = command_error.diagnostics.iter().any(|diagnostic| {
                matches!(
                    diagnostic.code,
                    sc_composer::DiagnosticCode::ErrValMissingRequired
                        | sc_composer::DiagnosticCode::ErrValMissingNestedField
                        | sc_composer::DiagnosticCode::ErrValShapeMismatch
                        | sc_composer::DiagnosticCode::ErrValArrayShapeMismatch
                        | sc_composer::DiagnosticCode::ErrValUnboundVariable
                )
            });
            if context_required {
                build_render_check_report(
                    meta,
                    RenderCheckState::ContextRequired,
                    diagnostics.clone(),
                )
            } else {
                build_render_check_report(
                    meta,
                    RenderCheckState::ContractInvalid,
                    diagnostics.clone(),
                )
            }
        }
    };
    present_checked_validation_report(&report, diagnostics, args.json, frontmatter)?;
    Ok(checked_validation_exit_code(&report))
}

#[derive(Debug)]
enum RenderCheckState {
    ContractInvalid,
    ContextRequired,
    RenderInvalid,
    RenderChecked { checked_context: String },
}

/// Build the stable checked-validation report without deciding how to present it.
fn build_render_check_report(
    meta: sc_composer::RenderCheckMeta,
    state: RenderCheckState,
    diagnostics: Vec<sc_composer::Diagnostic>,
) -> sc_composer::RenderCheckReport {
    match state {
        RenderCheckState::ContractInvalid => {
            sc_composer::RenderCheckReport::ContractInvalid { meta, diagnostics }
        }
        RenderCheckState::ContextRequired => {
            sc_composer::RenderCheckReport::ContextRequired { meta, diagnostics }
        }
        RenderCheckState::RenderInvalid => {
            sc_composer::RenderCheckReport::RenderInvalid { meta, diagnostics }
        }
        RenderCheckState::RenderChecked { checked_context } => {
            sc_composer::RenderCheckReport::RenderChecked {
                meta,
                checked_context,
                diagnostics,
            }
        }
    }
}

/// Present an already-built checked-validation report in the selected CLI format.
fn present_checked_validation_report(
    report: &sc_composer::RenderCheckReport,
    diagnostics: Vec<sc_composer::Diagnostic>,
    json: bool,
    frontmatter: serde_json::Value,
) -> Result<(), CommandError> {
    if json {
        let mut payload = checked_validation_json_payload(report)?;
        payload["frontmatter"] = frontmatter;
        print_json(payload, diagnostics).map_err(CommandError::usage)?;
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

pub(crate) fn context_summary(
    variable_sources: &BTreeMap<sc_composer::VariableName, sc_composer::VariableSource>,
) -> String {
    let mut explicit = Vec::new();
    let mut environment = Vec::new();
    let mut template_pack_defaults = Vec::new();
    let mut root_defaults = Vec::new();
    let mut included_defaults = Vec::new();

    for (name, source) in variable_sources {
        match source {
            sc_composer::VariableSource::ExplicitInput => explicit.push(name.to_string()),
            sc_composer::VariableSource::Environment => environment.push(name.to_string()),
            sc_composer::VariableSource::TemplateInputDefault => {
                template_pack_defaults.push(name.to_string());
            }
            sc_composer::VariableSource::FrontmatterDefault => root_defaults.push(name.to_string()),
            sc_composer::VariableSource::IncludedDefault => {
                included_defaults.push(name.to_string());
            }
            sc_composer::VariableSource::Builtin => {}
        }
    }

    format!(
        "{} explicit caller values{}; {} environment values{}; {} template-pack defaults{}; {} root frontmatter defaults{}; {} included frontmatter defaults{}",
        explicit.len(),
        format_context_names(&explicit),
        environment.len(),
        format_context_names(&environment),
        template_pack_defaults.len(),
        format_context_names(&template_pack_defaults),
        root_defaults.len(),
        format_context_names(&root_defaults),
        included_defaults.len(),
        format_context_names(&included_defaults),
    )
}

fn format_context_names(names: &[String]) -> String {
    if names.is_empty() {
        String::new()
    } else {
        format!(" ({})", names.join(", "))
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
    use super::{
        RenderCheckState, build_render_check_report, checked_validation_exit_code,
        checked_validation_json_payload, checked_validation_text_output, report_state,
    };
    use serde_json::json;

    #[test]
    fn checked_validation_report_states_preserve_presentation_and_exit_contracts() {
        let cases = [
            (RenderCheckState::ContractInvalid, "contract_invalid", false),
            (RenderCheckState::ContextRequired, "context_required", false),
            (RenderCheckState::RenderInvalid, "render_invalid", false),
            (
                RenderCheckState::RenderChecked {
                    checked_context: "1 explicit caller values (value)".to_owned(),
                },
                "render_checked",
                true,
            ),
        ];

        for (state, expected_state, expected_valid) in cases {
            let report = build_render_check_report(
                sc_composer::RenderCheckMeta::for_template("payload.json.j2"),
                state,
                Vec::new(),
            );

            assert_eq!(report_state(&report), expected_state);
            assert_eq!(
                checked_validation_text_output(&report),
                format!("state: {expected_state}\n")
            );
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
