use std::time::Instant;

use sc_composer::{DiagnosticCode, RecoveryHint, RecoveryHintKind};

use crate::CommandError;
use crate::cli::{Cli, Command, ExamplesSubcommand, TemplatesSubcommand};
use crate::commands::bead::run_bead;
use crate::commands::compose::{run_named_lint, run_render, run_resolve, run_validate};
use crate::commands::examples::{run_examples_list, run_examples_render};
use crate::commands::extract::run_extract;
use crate::commands::help::run_help;
use crate::commands::reports::{
    ReportsSubcommand, run_report_catalog, run_report_render_many, run_reports_finalize,
    run_reports_index, run_reports_init, run_reports_publish_manifest, run_reports_render_spec,
    run_reports_smoke, run_reports_verify,
};
use crate::commands::template_init::{run_frontmatter_init, run_template_init};
use crate::commands::templates::{run_templates_add, run_templates_list, run_templates_render};
use crate::commands::verify::run_verify;
use crate::commands::workspace::{run_init, run_observability_health};
use crate::observer_impl::{CliObserver, CommandEndEvent, CommandStartEvent};

pub(crate) fn run(
    cli: Cli,
    observer: &mut CliObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let name = command_name(&cli.command);
    let json = crate::cli::command_wants_json(&cli.command);
    observe_command(observer, name, json, |observer| {
        dispatch(cli, observer, context)
    })
}

fn dispatch(
    cli: Cli,
    observer: &mut CliObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    match cli.command {
        Command::Reference(_) => {
            crate::print_json(
                Some(context),
                serde_json::json!({"model": crate::cli_reference::model()}),
                Vec::new(),
            )
            .map_err(CommandError::usage)?;
            Ok(crate::exit_codes::SUCCESS)
        }
        Command::Lint(args) => {
            if args.templates.is_empty() {
                run_repository_lint(&args, context)
            } else {
                run_named_lint(&args, context)
            }
        }
        Command::Help(args) => run_help(&args, context),
        Command::Render(args) => run_render(&args, observer, context),
        Command::Resolve(args) => run_resolve(&args, observer, context),
        Command::Validate(args) => run_validate(&args, observer, context),
        Command::Verify(args) => run_verify(&args, observer, context),
        Command::Extract(args) => run_extract(&args, context),
        Command::TemplateInit(args) => run_template_init(&args, context),
        Command::FrontmatterInit(args) => run_frontmatter_init(&args, context),
        Command::Init(args) => run_init(&args, context),
        Command::ObservabilityHealth(args) => run_observability_health(&args, observer, context),
        Command::Examples(args) => run_examples_command(&args, observer, context),
        Command::Templates(args) => run_templates_command(&args, observer, context),
        Command::Reports(args) => match &args.command {
            ReportsSubcommand::Init(args) => run_reports_init(args, context),
            ReportsSubcommand::Smoke(args) => run_reports_smoke(args, observer, context),
            ReportsSubcommand::Finalize(args) => run_reports_finalize(args, context),
            ReportsSubcommand::RenderSpec(args) => run_reports_render_spec(args, context),
            ReportsSubcommand::Index(args) => run_reports_index(args, context),
            ReportsSubcommand::Verify(args) => run_reports_verify(args, context),
            ReportsSubcommand::PublishManifest(args) => run_reports_publish_manifest(args, context),
        },
        Command::Bead(args) => run_bead(&args, context),
        Command::ReportRenderMany(args) => run_report_render_many(&args, context),
        Command::ReportCatalog(args) => run_report_catalog(&args, context),
    }
}

fn command_name(command: &Command) -> &'static str {
    match command {
        Command::Reference(_) => "reference",
        Command::Lint(_) => "lint",
        Command::Help(_) => "help",
        Command::Render(_) => "render",
        Command::Resolve(_) => "resolve",
        Command::Validate(_) => "validate",
        Command::Verify(_) => "verify",
        Command::Extract(_) => "extract",
        Command::TemplateInit(_) => "template-init",
        Command::FrontmatterInit(_) => "frontmatter-init",
        Command::Init(_) => "init",
        Command::ObservabilityHealth(_) => "observability-health",
        Command::Examples(_) => "examples",
        Command::Templates(_) => "templates",
        Command::Bead(_) => "bead",
        Command::ReportRenderMany(_) => "report-render-many",
        Command::ReportCatalog(_) => "report-catalog",
        Command::Reports(args) => match &args.command {
            ReportsSubcommand::Init(_) => "reports-init",
            ReportsSubcommand::Smoke(_) => "reports-smoke",
            ReportsSubcommand::Finalize(_) => "reports-finalize",
            ReportsSubcommand::RenderSpec(_) => "reports-render-spec",
            ReportsSubcommand::Index(_) => "reports-index",
            ReportsSubcommand::Verify(_) => "reports-verify",
            ReportsSubcommand::PublishManifest(_) => "reports-publish-manifest",
        },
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
    let result =
        sc_composer::lint_repository_report(&args.root, &roots).map_err(CommandError::compose)?;
    if args.json {
        crate::print_json(Some(context), &result, Vec::new()).map_err(CommandError::usage)?;
    } else {
        let outcome = match result.outcome {
            sc_composer::RepositoryLintOutcome::Passed => "Pass",
            sc_composer::RepositoryLintOutcome::Failed => "Failed",
            sc_composer::RepositoryLintOutcome::ConfigError => "ConfigError",
        };
        println!(
            "template-contracts: {outcome} ({} findings; report {})",
            result.findings_count, result.report
        );
    }
    Ok(match result.outcome {
        sc_composer::RepositoryLintOutcome::Passed => crate::exit_codes::SUCCESS,
        sc_composer::RepositoryLintOutcome::Failed => crate::exit_codes::VALIDATION_OR_RENDER_FAIL,
        sc_composer::RepositoryLintOutcome::ConfigError => crate::exit_codes::USAGE_FAIL,
    })
}

pub(crate) fn observe_command(
    observer: &mut CliObserver,
    command_name: &str,
    json_output: bool,
    action: impl FnOnce(&mut CliObserver) -> Result<i32, CommandError>,
) -> Result<i32, CommandError> {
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
        Some(ExamplesSubcommand::List(list_args)) => run_examples_list(list_args, context),
        None => match args.name.as_deref() {
            Some(name) => run_examples_render(args, name, observer, context),
            None => run_examples_list(
                &crate::cli::ListArgs {
                    json: args.render.json,
                },
                context,
            ),
        },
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
        Some(TemplatesSubcommand::List(args)) => run_templates_list(args, context),
        Some(TemplatesSubcommand::Add(args)) => run_templates_add(args, context),
        None => run_templates_render(args, observer, context),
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
