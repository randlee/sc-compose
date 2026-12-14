use crate::config_context::CommandContext;

use super::map_report_error;
use crate::commands::reports::{ReportsFinalizeArgs, ReportsPublishManifestArgs};
use crate::exit_codes;
use crate::path_utils::to_forward_slash;
use crate::{CommandError, print_json};
use sc_compose_reports::{
    ReportsFinalizeOptions, ReportsPublishManifestOptions, reports_finalize,
    reports_publish_manifest,
};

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

    if args.json {
        print_json(Some(context), &result, Vec::new()).map_err(CommandError::usage)?;
    } else {
        println!("report_id: {}", result.report_id);
        println!("kind: {}", result.kind);
        println!("produced_at: {}", result.produced_at);
        println!("status: {}", result.status);
        println!("entrypoint: {}", to_forward_slash(&result.entrypoint));
        println!("metadata: {}", to_forward_slash(&result.metadata));
        for artifact in &result.latest_artifacts {
            println!("artifact: {}", to_forward_slash(artifact));
        }
        for artifact in &result.archived_artifacts {
            println!("archived: {}", to_forward_slash(artifact));
        }
    }
    Ok(exit_codes::SUCCESS)
}

pub(crate) fn run_reports_publish_manifest(
    args: &ReportsPublishManifestArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let result = reports_publish_manifest(&args.root, ReportsPublishManifestOptions)
        .map_err(map_report_error)?;
    if args.json {
        print_json(Some(context), &result, Vec::new()).map_err(CommandError::usage)?;
    } else {
        println!("manifest: {}", to_forward_slash(&result.manifest_path));
        println!("reports: {}", result.report_count);
        for report in &result.manifest.reports {
            println!(
                "{} kind={} entrypoint={}",
                report.report_id,
                report.kind,
                to_forward_slash(&report.entrypoint)
            );
            if let Some(archive_root) = &report.archive_root {
                println!("archive_root: {}", to_forward_slash(archive_root));
            }
            for file in &report.files {
                println!(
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
