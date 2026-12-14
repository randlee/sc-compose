use crate::config_context::CommandContext;

use super::map_report_error;
use crate::commands::reports::{ReportCatalogArgs, ReportRenderManyArgs, ReportsRenderSpecArgs};
use crate::exit_codes;
use crate::path_utils::to_forward_slash;
use crate::{CommandError, print_json};
use sc_compose_reports::{
    ReportRenderManyOptions, ReportsRenderSpecOptions, SourceSetDefinition, TemplateChoice,
    report_catalog, report_render_many, reports_render_spec,
};

pub(crate) fn run_reports_render_spec(
    args: &ReportsRenderSpecArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let result = reports_render_spec(
        &args.root,
        ReportsRenderSpecOptions {
            spec_path: args.spec_path.clone(),
            archive: args.archive,
        },
    )
    .map_err(map_report_error)?;
    if args.json {
        print_json(Some(context), &result, result.warnings.clone()).map_err(CommandError::usage)?;
    } else {
        println!("report_id: {}", result.report_id);
        println!("kind: {}", result.kind);
        println!("produced_at: {}", result.produced_at);
        println!("status: {}", result.status);
        println!("entrypoint: {}", to_forward_slash(&result.entrypoint));
        println!("metadata: {}", to_forward_slash(&result.metadata));
        for artifact in &result.artifacts {
            println!("artifact: {}", to_forward_slash(artifact));
        }
        for artifact in &result.archived_artifacts {
            println!("archived: {}", to_forward_slash(artifact));
        }
    }
    Ok(exit_codes::SUCCESS)
}

pub(crate) fn run_report_catalog(
    args: &ReportCatalogArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let catalog = report_catalog(&args.root).map_err(map_report_error)?;

    if args.json {
        print_json(Some(context), &catalog, Vec::new()).map_err(CommandError::usage)?;
    } else {
        println!("catalog: {}", to_forward_slash(&catalog.catalog_path));
        println!("reports: {}", catalog.reports.len());
        for report in &catalog.reports {
            println!(
                "{} kind={} producer={} required={} entrypoint={} metadata={}",
                report.id,
                report.kind,
                report.producer,
                report.required,
                to_forward_slash(&report.entrypoint),
                to_forward_slash(&report.metadata)
            );
        }
    }

    Ok(exit_codes::SUCCESS)
}

pub(crate) fn run_report_render_many(
    args: &ReportRenderManyArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let template = args
        .template_family
        .clone()
        .map(TemplateChoice::Family)
        .or_else(|| args.template.clone().map(TemplateChoice::Selector));
    let request = ReportRenderManyOptions {
        source_set: SourceSetDefinition {
            id: args.id.clone(),
            glob: args.glob.clone(),
            template,
            output_dir: args.output_dir.clone(),
        },
    };
    let result = report_render_many(&args.root, request).map_err(map_report_error)?;

    if args.json {
        print_json(Some(context), &result, Vec::new()).map_err(CommandError::usage)?;
    } else {
        println!("manifest: {}", to_forward_slash(&result.manifest_path));
        println!("outputs: {}", result.generated_outputs.len());
        for output in &result.generated_outputs {
            println!("generated: {}", to_forward_slash(output));
        }
    }

    Ok(exit_codes::SUCCESS)
}
