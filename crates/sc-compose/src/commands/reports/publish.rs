use crate::config_context::CommandContext;

use super::map_report_error;
use crate::commands::reports::{ReportsFinalizeArgs, ReportsPublishManifestArgs};
use crate::exit_codes;
use crate::{CommandError, print_json};
use sc_compose_reports::{
    ReportsFinalizeOptions, ReportsPublishManifestOptions, reports_finalize,
    reports_publish_manifest,
};
use sc_composer::to_forward_slash;

pub(crate) fn run_reports_finalize(
    args: &ReportsFinalizeArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let result = reports_finalize(
        &args.root,
        ReportsFinalizeOptions {
            report_id: args.report_id.clone(),
            kind: args.kind.clone(),
            status: args.status.clone(),
            entrypoint: args.entrypoint.clone(),
            artifacts: args.artifacts.clone(),
            archive: args.archive,
        },
    )
    .map_err(map_report_error)?;

    if context.json {
        print_json(Some(context), &result, Vec::new())?;
    } else {
        print_report_result!(&result, result.latest_artifacts);
    }
    Ok(exit_codes::SUCCESS)
}

pub(crate) fn run_reports_publish_manifest(
    args: &ReportsPublishManifestArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let result = reports_publish_manifest(&args.root, ReportsPublishManifestOptions)
        .map_err(map_report_error)?;
    if context.json {
        print_json(Some(context), &result, Vec::new())?;
    } else {
        crate::checked_println!("manifest: {}", to_forward_slash(&result.manifest_path));
        crate::checked_println!("reports: {}", result.report_count);
        for report in &result.manifest.reports {
            crate::checked_println!(
                "{} kind={} entrypoint={}",
                report.report_id,
                report.kind,
                to_forward_slash(&report.entrypoint)
            );
            if let Some(archive_root) = &report.archive_root {
                crate::checked_println!("archive_root: {}", to_forward_slash(archive_root));
            }
            for file in &report.files {
                crate::checked_println!(
                    "file role={} path={} publish_to={}",
                    file.role,
                    to_forward_slash(&file.path),
                    to_forward_slash(&file.publish_to)
                );
            }
        }
    }
    Ok(exit_codes::SUCCESS)
}
