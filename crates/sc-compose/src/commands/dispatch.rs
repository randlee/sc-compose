use std::time::Instant;

use sc_composer::{CompositionObserver, DiagnosticCode, RecoveryHint, RecoveryHintKind};

use crate::CommandError;
use crate::cli::{Cli, Command, ExamplesSubcommand, TemplatesSubcommand};
use crate::commands::bead::run_bead;
use crate::commands::compose::{run_render, run_resolve, run_validate};
use crate::commands::examples::{run_examples_list, run_examples_render};
use crate::commands::extract::run_extract;
use crate::commands::help::run_help;
use crate::commands::reports::{
    ReportsArgs, ReportsSubcommand, run_report_catalog, run_report_render_many,
    run_reports_finalize, run_reports_index, run_reports_init, run_reports_publish_manifest,
    run_reports_render_spec, run_reports_smoke, run_reports_verify,
};
use crate::commands::sc_lint::run_sc_lint_command;
use crate::commands::template_init::{run_frontmatter_init, run_template_init};
use crate::commands::templates::{run_templates_add, run_templates_list, run_templates_render};
use crate::commands::verify::run_verify;
use crate::commands::workspace::{run_init, run_observability_health};
use crate::observer_impl::{
    CliObserver, CommandEndEvent, CommandLifecycleObserver, CommandStartEvent,
};

pub(crate) fn run(
    cli: Cli,
    observer: &mut CliObserver,
    settings: &sc_compose_config::Settings,
) -> Result<i32, CommandError> {
    let json = cli.json;
    let pass_inputs = cli.pass_inputs;
    match cli.command {
        Command::Reference(_) => observe_command(observer, "reference", json, |_observer| {
            crate::print_json(
                serde_json::json!({"model": crate::cli_reference::model()}),
                Vec::new(),
            )
            .map_err(CommandError::usage)?;
            Ok(0)
        }),
        Command::Lint(args) => observe_command(observer, "lint", json, |_observer| {
            run_sc_lint_command(json, &args, &settings.roots)
        }),
        Command::Help(args) => run_help(json, &args),
        Command::Render(args) => observe_command(observer, "render", json, |observer| {
            run_render(json, &args, observer, &settings.roots, &pass_inputs)
        }),
        Command::Resolve(args) => observe_command(observer, "resolve", json, |observer| {
            run_resolve(json, &args, observer, &settings.roots)
        }),
        Command::Validate(args) => observe_command(observer, "validate", json, |observer| {
            run_validate(json, &args, observer, &settings.roots, &pass_inputs)
        }),
        Command::Verify(args) => observe_command(observer, "verify", json, |observer| {
            run_verify(json, &args, observer, &settings.roots, &pass_inputs)
        }),
        Command::Extract(args) => observe_command(observer, "extract", json, |_observer| {
            run_extract(json, &args)
        }),
        Command::TemplateInit(args) => {
            observe_command(observer, "template-init", json, |_observer| {
                run_template_init(json, &args, &pass_inputs)
            })
        }
        Command::FrontmatterInit(args) => {
            observe_command(observer, "frontmatter-init", json, |_observer| {
                run_frontmatter_init(json, &args)
            })
        }
        Command::Init(args) => {
            observe_command(observer, "init", json, |_observer| run_init(json, &args))
        }
        Command::ObservabilityHealth(args) => {
            observe_command(observer, "observability-health", json, |observer| {
                run_observability_health(json, &args, observer)
            })
        }
        Command::Examples(args) => run_examples_command(json, &args, observer, settings),
        Command::Templates(args) => run_templates_command(json, &args, observer, settings),
        Command::Reports(args) => run_reports_command(json, &args, observer, settings),
        Command::Bead(args) => run_bead(json, &args, settings),
        Command::ReportRenderMany(args) => {
            observe_command(observer, "report-render-many", json, |_observer| {
                run_report_render_many(json, &args)
            })
        }
        Command::ReportCatalog(args) => {
            observe_command(observer, "report-catalog", json, |_observer| {
                run_report_catalog(json, &args)
            })
        }
    }
}

fn run_reports_command(
    json: bool,
    args: &ReportsArgs,
    observer: &mut CliObserver,
    settings: &sc_compose_config::Settings,
) -> Result<i32, CommandError> {
    match &args.command {
        ReportsSubcommand::Init(init_args) => {
            observe_command(observer, "reports-init", json, |_observer| {
                run_reports_init(json, init_args)
            })
        }
        ReportsSubcommand::Smoke(smoke_args) => {
            observe_command(observer, "reports-smoke", json, |observer| {
                run_reports_smoke(json, smoke_args, observer, &settings.roots)
            })
        }
        ReportsSubcommand::Finalize(finalize_args) => {
            observe_command(observer, "reports-finalize", json, |_observer| {
                run_reports_finalize(json, finalize_args)
            })
        }
        ReportsSubcommand::RenderSpec(render_args) => {
            observe_command(observer, "reports-render-spec", json, |_observer| {
                run_reports_render_spec(json, render_args)
            })
        }
        ReportsSubcommand::Index(index_args) => {
            observe_command(observer, "reports-index", json, |_observer| {
                run_reports_index(json, index_args)
            })
        }
        ReportsSubcommand::Verify(verify_args) => {
            observe_command(observer, "reports-verify", json, |_observer| {
                run_reports_verify(json, verify_args)
            })
        }
        ReportsSubcommand::PublishManifest(publish_args) => {
            observe_command(observer, "reports-publish-manifest", json, |_observer| {
                run_reports_publish_manifest(json, publish_args)
            })
        }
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
    json: bool,
    args: &crate::cli::ExamplesArgs,
    observer: &mut CliObserver,
    settings: &sc_compose_config::Settings,
) -> Result<i32, CommandError> {
    if args.render.append.is_some() {
        return Err(append_requires_render());
    }
    match &args.command {
        Some(ExamplesSubcommand::List(list_args)) => {
            observe_command(observer, "examples", json, |_observer| {
                run_examples_list(json, list_args, settings)
            })
        }
        None => observe_command(observer, "examples", json, |observer| {
            match args.name.as_deref() {
                Some(name) => run_examples_render(json, args, name, observer, settings),
                None => run_examples_list(json, &crate::cli::ListArgs, settings),
            }
        }),
    }
}

fn run_templates_command(
    json: bool,
    args: &crate::cli::TemplatesArgs,
    observer: &mut CliObserver,
    settings: &sc_compose_config::Settings,
) -> Result<i32, CommandError> {
    if args.render.append.is_some() {
        return Err(append_requires_render());
    }
    match &args.command {
        Some(TemplatesSubcommand::List(list_args)) => {
            observe_command(observer, "templates", json, |_observer| {
                run_templates_list(json, list_args, settings)
            })
        }
        Some(TemplatesSubcommand::Add(add_args)) => {
            observe_command(observer, "templates", json, |_observer| {
                run_templates_add(json, add_args, settings)
            })
        }
        None => observe_command(observer, "templates", json, |observer| {
            run_templates_render(json, args, observer, settings)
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
