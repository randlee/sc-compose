use crate::config_context::CommandContext;

use super::{map_report_error, print_report_result, report_cmd};
use crate::CommandError;
use crate::commands::emit;
use crate::commands::reports::{ReportRenderManyArgs, ReportsRenderSpecArgs, RootArgs};
use crate::exit_codes;
use sc_compose_reports::{
    ReportsRenderSpecOptions, SourceSetDefinition, TemplateChoice, report_catalog,
    report_render_many, reports_render_spec,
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
    emit(
        context,
        &result,
        &result.warnings,
        exit_codes::SUCCESS,
        || {
            print_report_result(
                (
                    &result.report.report_id,
                    &result.report.kind,
                    &result.report.produced_at,
                    &result.report.status,
                ),
                (
                    &result.report.entrypoint,
                    &result.report.metadata,
                    &result.report.latest_artifacts,
                    &result.report.archived_artifacts,
                ),
            )?;
            Ok(())
        },
    )
}

pub(crate) fn run_report_catalog(
    args: &RootArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    report_cmd(context, report_catalog(&args.root), |catalog| {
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
        Ok(())
    })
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
    let request = SourceSetDefinition {
        glob: args.glob.clone(),
        template,
        output_dir: args.output_dir.clone(),
    };
    report_cmd(
        context,
        report_render_many(&args.root, &request),
        |result| {
            crate::checked_println!("manifest: {}", to_forward_slash(&result.manifest_path));
            crate::checked_println!("outputs: {}", result.generated_outputs.len());
            for output in &result.generated_outputs {
                crate::checked_println!("generated: {}", to_forward_slash(output));
            }
            Ok(())
        },
    )
}
