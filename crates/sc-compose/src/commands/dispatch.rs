use std::time::Instant;

use sc_composer::{CompositionObserver, DiagnosticCode, RecoveryHint, RecoveryHintKind};
use serde_json::{Value, json};

use crate::CommandError;
use crate::cli::{Cli, Command, ExamplesSubcommand, TemplatesSubcommand};
use crate::commands::bead::run_bead;
use crate::commands::compose::{run_named_lint, run_render, run_resolve, run_validate};
use crate::commands::examples::{run_examples_list, run_examples_render};
use crate::commands::extract::run_extract;
use crate::commands::help::run_help;
use crate::commands::reports::{
    ReportsArgs, ReportsSubcommand, run_report_catalog, run_report_render_many,
    run_reports_finalize, run_reports_index, run_reports_init, run_reports_publish_manifest,
    run_reports_render_spec, run_reports_smoke, run_reports_verify,
};
use crate::commands::template_init::{run_frontmatter_init, run_template_init};
use crate::commands::template_lint::lint_repository_templates;
use crate::commands::templates::{run_templates_add, run_templates_list, run_templates_render};
use crate::commands::verify::run_verify;
use crate::commands::workspace::{run_init, run_observability_health};
use crate::observer_impl::{
    CliObserver, CommandEndEvent, CommandLifecycleObserver, CommandStartEvent,
};

pub(crate) fn run(
    cli: Cli,
    observer: &mut CliObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    match cli.command {
        Command::Reference(args) => {
            observe_command(observer, "reference", args.json, |_observer| {
                crate::print_json(
                    Some(context),
                    serde_json::json!({"model": crate::cli_reference::model()}),
                    Vec::new(),
                )
                .map_err(CommandError::usage)?;
                Ok(0)
            })
        }
        Command::Lint(args) => observe_command(observer, "lint", args.json, |_observer| {
            if args.templates.is_empty() {
                run_repository_lint(&args, context)
            } else {
                run_named_lint(&args, context)
            }
        }),
        Command::Help(args) => run_help(&args, context),
        Command::Render(args) => {
            observe_command(observer, "render", args.render.json, |observer| {
                run_render(&args, observer, context)
            })
        }
        Command::Resolve(args) => observe_command(observer, "resolve", args.json, |observer| {
            run_resolve(&args, observer, context)
        }),
        Command::Validate(args) => observe_command(observer, "validate", args.json, |observer| {
            run_validate(&args, observer, context)
        }),
        Command::Verify(args) => observe_command(observer, "verify", args.json, |observer| {
            run_verify(&args, observer, context)
        }),
        Command::Extract(args) => observe_command(observer, "extract", args.json, |_observer| {
            run_extract(&args, context)
        }),
        Command::TemplateInit(args) => {
            observe_command(observer, "template-init", args.json, |_observer| {
                run_template_init(&args, context)
            })
        }
        Command::FrontmatterInit(args) => {
            observe_command(observer, "frontmatter-init", args.json, |_observer| {
                run_frontmatter_init(&args, context)
            })
        }
        Command::Init(args) => observe_command(observer, "init", args.json, |_observer| {
            run_init(&args, context)
        }),
        Command::ObservabilityHealth(args) => {
            observe_command(observer, "observability-health", args.json, |observer| {
                run_observability_health(&args, observer, context)
            })
        }
        Command::Examples(args) => run_examples_command(&args, observer, context),
        Command::Templates(args) => run_templates_command(&args, observer, context),
        Command::Reports(args) => run_reports_command(&args, observer, context),
        Command::Bead(args) => run_bead(&args, context),
        Command::ReportRenderMany(args) => {
            observe_command(observer, "report-render-many", args.json, |_observer| {
                run_report_render_many(&args, context)
            })
        }
        Command::ReportCatalog(args) => {
            observe_command(observer, "report-catalog", args.json, |_observer| {
                run_report_catalog(&args, context)
            })
        }
    }
}

fn run_repository_lint(
    args: &crate::cli::LintArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let roots = context
        .settings
        .allowed_roots
        .iter()
        .map(|root| sc_composer::ConfiningRoot::from_path_buf(root.path.clone()))
        .collect::<Vec<_>>();
    let report = lint_repository_templates(&args.root, &roots);
    let (raw_payload, raw_json, exit_status) = lint_payload(report);
    let result = repository_lint_result(&raw_payload, &raw_json, exit_status);
    write_repository_lint_artifacts(&args.root, &result)?;

    if args.json {
        crate::print_json(Some(context), &result, Vec::new()).map_err(CommandError::usage)?;
    } else {
        print_repository_lint_summary(&result);
    }

    Ok(exit_status)
}

fn lint_payload(
    result: Result<crate::commands::template_lint::TemplateContractsReport, CommandError>,
) -> (Value, String, i32) {
    match result {
        Ok(report) => {
            let status = match report.outcome {
                sc_composer::TemplateContractsOutcome::Passed => 0,
                sc_composer::TemplateContractsOutcome::Failed => 2,
            };
            (report.payload, report.raw_json, status)
        }
        Err(error) => {
            let payload = json!({
                "ok": false,
                "command": "template-contracts",
                "error": {
                    "code": "CLI.CONFIG_ERROR",
                    "kind": "configuration",
                    "message": error.to_string(),
                },
                "data": {
                    "status": "config_error",
                    "findings": [],
                    "context_backed_render": false,
                },
                "diagnostics": [],
            });
            let raw_json =
                serde_json::to_string_pretty(&payload).unwrap_or_else(|_| String::from("{}"));
            (payload, raw_json, 3)
        }
    }
}

fn repository_lint_result(raw_payload: &Value, raw_json: &str, exit_status: i32) -> Value {
    let findings = raw_payload
        .pointer("/data/findings")
        .cloned()
        .filter(Value::is_array)
        .unwrap_or_else(|| Value::Array(Vec::new()));
    let findings_count = findings.as_array().map_or(0, Vec::len);
    let diagnostics = raw_payload
        .get("diagnostics")
        .cloned()
        .filter(|value| value.as_array().is_some_and(|items| !items.is_empty()))
        .or_else(|| raw_payload.get("error").map(|error| json!([error])))
        .unwrap_or_else(|| Value::Array(Vec::new()));
    let outcome =
        if raw_payload.pointer("/error/code").and_then(Value::as_str) == Some("CLI.CONFIG_ERROR") {
            "config_error"
        } else if exit_status == 0 {
            "pass"
        } else {
            "failed"
        };
    json!({
        "command_id": "template-contracts",
        "target": "template-contracts",
        "outcome": outcome,
        "exit_status": exit_status,
        "stdout": raw_json,
        "stderr": "",
        "raw_payload": raw_payload,
        "diagnostics": diagnostics,
        "findings": findings,
        "findings_count": findings_count,
        "raw_artifact": "reports/latest/sc-lint/raw/template-contracts.json",
        "report": "reports/latest/sc-lint/index.html",
    })
}

fn write_repository_lint_artifacts(
    root: &std::path::Path,
    result: &Value,
) -> Result<(), CommandError> {
    let raw_path = root.join("reports/latest/sc-lint/raw/template-contracts.json");
    let report_path = root.join("reports/latest/sc-lint/index.html");
    let raw_json = result["stdout"].as_str().unwrap_or_default();
    std::fs::create_dir_all(raw_path.parent().expect("raw artifact has a parent"))
        .and_then(|()| std::fs::write(&raw_path, raw_json))
        .map_err(|error| report_write_error("raw", &error))?;
    std::fs::create_dir_all(report_path.parent().expect("report has a parent"))
        .and_then(|()| {
            std::fs::write(
                &report_path,
                render_repository_lint_report(
                    result,
                    "reports/latest/sc-lint/raw/template-contracts.json",
                ),
            )
        })
        .map_err(|error| report_write_error("HTML", &error))
}

fn report_write_error(kind: &str, error: &std::io::Error) -> CommandError {
    CommandError::usage_with_code(
        anyhow::anyhow!("write template lint {kind} report: {error}"),
        sc_composer::DiagnosticCode::ErrRenderWrite,
    )
}

fn print_repository_lint_summary(result: &Value) {
    let outcome_display = match result["outcome"].as_str() {
        Some("pass") => "Pass",
        Some("config_error") => "ConfigError",
        _ => "Failed",
    };
    println!(
        "template-contracts: {outcome_display} ({} findings; report {})",
        result["findings_count"].as_u64().unwrap_or(0),
        result["report"].as_str().unwrap_or_default(),
    );
}

fn render_repository_lint_report(result: &serde_json::Value, raw_artifact: &str) -> String {
    fn pretty(value: &Value) -> String {
        serde_json::to_string_pretty(value).unwrap_or_else(|_| String::from("null"))
    }

    fn escape(value: &str) -> String {
        value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#39;")
    }

    let command = result["command_id"]
        .as_str()
        .unwrap_or("template-contracts");
    let outcome = result["outcome"].as_str().unwrap_or("failed");
    let count = result["findings_count"].as_u64().unwrap_or(0);
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>sc-lint {}</title></head><body><h1>sc-lint report</h1><dl><dt>Command</dt><dd>{}</dd><dt>Status</dt><dd class=\"{}\">{}</dd><dt>Findings</dt><dd>{}</dd><dt>Raw payload</dt><dd><a href=\"{}\">{}</a></dd></dl><h2>Diagnostics</h2><pre>{}</pre><h2>Findings</h2><pre>{}</pre><details><summary>Full JSON envelope</summary><pre>{}</pre></details></body></html>",
        escape(command),
        escape(command),
        escape(outcome),
        escape(outcome),
        count,
        escape(
            raw_artifact
                .strip_prefix("reports/latest/sc-lint/")
                .unwrap_or(raw_artifact)
        ),
        escape(raw_artifact),
        escape(&pretty(&result["diagnostics"])),
        escape(&pretty(&result["findings"])),
        escape(&pretty(result)),
    )
}

fn run_reports_command(
    args: &ReportsArgs,
    observer: &mut CliObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    match &args.command {
        ReportsSubcommand::Init(init_args) => {
            observe_command(observer, "reports-init", init_args.json, |_observer| {
                run_reports_init(init_args, context)
            })
        }
        ReportsSubcommand::Smoke(smoke_args) => {
            observe_command(observer, "reports-smoke", smoke_args.json, |observer| {
                run_reports_smoke(smoke_args, observer, context)
            })
        }
        ReportsSubcommand::Finalize(finalize_args) => observe_command(
            observer,
            "reports-finalize",
            finalize_args.json,
            |_observer| run_reports_finalize(finalize_args, context),
        ),
        ReportsSubcommand::RenderSpec(render_args) => observe_command(
            observer,
            "reports-render-spec",
            render_args.json,
            |_observer| run_reports_render_spec(render_args, context),
        ),
        ReportsSubcommand::Index(index_args) => {
            observe_command(observer, "reports-index", index_args.json, |_observer| {
                run_reports_index(index_args, context)
            })
        }
        ReportsSubcommand::Verify(verify_args) => {
            observe_command(observer, "reports-verify", verify_args.json, |_observer| {
                run_reports_verify(verify_args, context)
            })
        }
        ReportsSubcommand::PublishManifest(publish_args) => observe_command(
            observer,
            "reports-publish-manifest",
            publish_args.json,
            |_observer| run_reports_publish_manifest(publish_args, context),
        ),
    }
}

pub(crate) fn observe_command<O>(
    observer: &mut O,
    command_name: &str,
    json_output: bool,
    action: impl FnOnce(&mut O) -> Result<i32, CommandError>,
) -> Result<i32, CommandError>
where
    O: CompositionObserver + CommandLifecycleObserver,
{
    let started = Instant::now();
    observer.on_command_start(&CommandStartEvent {
        command_name: command_name.to_owned(),
        json_output,
    });
    let result = action(observer);
    let exit_code = match &result {
        Ok(code) => *code,
        Err(error) => error.exit_code,
    };
    observer.on_command_end(&CommandEndEvent {
        command_name: command_name.to_owned(),
        exit_code,
        success: result.is_ok(),
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        json_output,
        diagnostic_code: result
            .as_ref()
            .err()
            .and_then(|error| error.diagnostic_code.map(|code| code.as_str().to_owned())),
        diagnostic_message: result.as_ref().err().and_then(|error| {
            error
                .diagnostics
                .first()
                .map(|diagnostic| diagnostic.message.clone())
        }),
    });
    result
}

fn run_examples_command(
    args: &crate::cli::ExamplesArgs,
    observer: &mut CliObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if args.render.append.is_some() {
        return Err(append_requires_render());
    }
    match &args.command {
        Some(ExamplesSubcommand::List(list_args)) => {
            observe_command(observer, "examples", list_args.json, |_observer| {
                run_examples_list(list_args, context)
            })
        }
        None => observe_command(
            observer,
            "examples",
            args.render.json,
            |observer| match args.name.as_deref() {
                Some(name) => run_examples_render(args, name, observer, context),
                None => run_examples_list(
                    &crate::cli::ListArgs {
                        json: args.render.json,
                    },
                    context,
                ),
            },
        ),
    }
}

fn run_templates_command(
    args: &crate::cli::TemplatesArgs,
    observer: &mut CliObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if args.render.append.is_some() {
        return Err(append_requires_render());
    }
    match &args.command {
        Some(TemplatesSubcommand::List(list_args)) => {
            observe_command(observer, "templates", list_args.json, |_observer| {
                run_templates_list(list_args, context)
            })
        }
        Some(TemplatesSubcommand::Add(add_args)) => {
            observe_command(observer, "templates", add_args.json, |_observer| {
                run_templates_add(add_args, context)
            })
        }
        None => observe_command(observer, "templates", args.render.json, |observer| {
            run_templates_render(args, observer, context)
        }),
    }
}

fn append_requires_render() -> CommandError {
    CommandError::usage_with_code_and_hints(
        anyhow::anyhow!("--append is only supported by sc-compose render"),
        DiagnosticCode::ErrConfigMode,
        vec![RecoveryHint::new(RecoveryHintKind::RunCommand {
            command: "sc-compose render ... --append <file>".into(),
        })],
    )
}
