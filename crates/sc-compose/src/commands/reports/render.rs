use crate::config_context::CommandContext;

use super::map_report_error;
use crate::commands::reports::{ReportCatalogArgs, ReportRenderManyArgs, ReportsRenderSpecArgs};
use crate::exit_codes;
use crate::{CommandError, print_json};
use sc_compose_reports::{
    ReportRenderManyOptions, ReportsRenderSpecOptions, SourceSetDefinition, TemplateChoice,
    report_catalog, report_render_many, reports_render_spec,
};
use sc_composer::to_forward_slash;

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
    if context.json {
        print_json(Some(context), &result, result.warnings.clone())?;
    } else {
        print_report_result!(&result, result.artifacts);
    }
    Ok(exit_codes::SUCCESS)
}

pub(crate) fn run_report_catalog(
    args: &ReportCatalogArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let catalog = report_catalog(&args.root).map_err(map_report_error)?;

    if context.json {
        print_json(Some(context), &catalog, Vec::new())?;
    } else {
        crate::checked_println!("catalog: {}", to_forward_slash(&catalog.catalog_path));
        crate::checked_println!("reports: {}", catalog.reports.len());
        for report in &catalog.reports {
            crate::checked_println!(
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

    if context.json {
        print_json(Some(context), &result, Vec::new())?;
    } else {
        crate::checked_println!("manifest: {}", to_forward_slash(&result.manifest_path));
        crate::checked_println!("outputs: {}", result.generated_outputs.len());
        for output in &result.generated_outputs {
            crate::checked_println!("generated: {}", to_forward_slash(output));
        }
    }

    Ok(exit_codes::SUCCESS)
}
