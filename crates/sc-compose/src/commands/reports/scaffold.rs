use crate::config_context::CommandContext;
use sc_composer::{CompositionObserver, ConfiningRoot};

use super::map_report_error;
use crate::commands::reports::{
    ReportsIndexArgs, ReportsInitArgs, ReportsSmokeArgs, ReportsVerifyArgs,
};
use crate::exit_codes;
use crate::path_utils::to_forward_slash;
use crate::{CommandError, print_diagnostic_messages, print_json};
use sc_compose_reports::{
    ReportsIndexOptions, ReportsInitOptions, ReportsSmokeOptions, ReportsVerifyOptions,
    reports_index, reports_init, reports_smoke, reports_verify,
};

pub(crate) fn run_reports_init(
    args: &ReportsInitArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let result = reports_init(&args.root, ReportsInitOptions).map_err(map_report_error)?;
    if args.json {
        print_json(Some(context), &result, Vec::new()).map_err(CommandError::usage)?;
    } else {
        println!(
            "workspace_root: {}",
            to_forward_slash(&result.workspace_root)
        );
        for path in &result.created_paths {
            println!("created: {path}");
        }
    }
    Ok(exit_codes::SUCCESS)
}

pub(crate) fn run_reports_smoke(
    args: &ReportsSmokeArgs,
    observer: &mut dyn CompositionObserver,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let options = ReportsSmokeOptions {
        fixture: args.fixture.clone(),
        vars: args.vars.clone(),
        archive: args.archive,
        allowed_roots: context
            .settings
            .allowed_roots
            .iter()
            .map(|root| ConfiningRoot::from_path_buf(root.path.clone()))
            .collect(),
    };
    let result = reports_smoke(&args.root, options, observer).map_err(map_report_error)?;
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
        if !result.warnings.is_empty() {
            print_diagnostic_messages(&result.warnings);
        }
    }
    Ok(exit_codes::SUCCESS)
}

pub(crate) fn run_reports_index(
    args: &ReportsIndexArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let index = reports_index(&args.root, ReportsIndexOptions).map_err(map_report_error)?;
    if args.json {
        print_json(Some(context), &index, Vec::new()).map_err(CommandError::usage)?;
    } else {
        println!("reports: {}", index.entries.len());
        for entry in &index.entries {
            println!(
                "{} kind={} required={} status={} entrypoint={} metadata={}",
                entry.report_id,
                entry.kind,
                entry.required,
                entry.status.as_deref().unwrap_or("missing"),
                to_forward_slash(&entry.entrypoint),
                to_forward_slash(&entry.metadata)
            );
            if !entry.missing_paths.is_empty() {
                for missing in &entry.missing_paths {
                    println!("missing: {}", to_forward_slash(missing));
                }
            }
        }
    }
    Ok(exit_codes::SUCCESS)
}

pub(crate) fn run_reports_verify(
    args: &ReportsVerifyArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let result = reports_verify(&args.root, ReportsVerifyOptions).map_err(map_report_error)?;
    if args.json {
        print_json(Some(context), &result, Vec::new()).map_err(CommandError::usage)?;
    } else {
        println!(
            "verified required reports: {}/{}",
            result.verified_count, result.required_count
        );
    }
    Ok(exit_codes::SUCCESS)
}
