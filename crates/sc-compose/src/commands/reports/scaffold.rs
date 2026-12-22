use crate::config_context::CommandContext;
use sc_composer::CompositionObserver;

use super::{print_report_result, report_cmd};
use crate::commands::emit;
use crate::commands::reports::{ReportsSmokeArgs, RootArgs};
use crate::exit_codes;
use crate::{CommandError, print_diagnostic_messages};
use sc_compose_reports::{
    ReportsSmokeOptions, reports_index, reports_init, reports_smoke, reports_verify,
};
use sc_composer::to_forward_slash;

pub(crate) fn run_reports_init(
    args: &RootArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    report_cmd(context, reports_init(&args.root), |result| {
        crate::checked_println!(
            "workspace_root: {}",
            to_forward_slash(&result.workspace_root)
        );
        for path in &result.created_paths {
            crate::checked_println!("created: {path}");
        }
        Ok(())
    })
}

pub(crate) fn run_reports_smoke(
    args: &ReportsSmokeArgs,
    observer: &mut dyn CompositionObserver,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    let resolver_policy = context.resolver_policy();
    let options = ReportsSmokeOptions {
        fixture: args.fixture.clone(),
        vars: args.vars.clone(),
        archive: args.archive,
        allowed_roots: context.confining_roots(),
        skipped_roots: resolver_policy.skipped_roots,
        root_labels: resolver_policy.root_labels,
    };
    let result = reports_smoke(&args.root, options, observer)?;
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
            if !result.warnings.is_empty() {
                print_diagnostic_messages(&result.warnings)?;
            }
            Ok(())
        },
    )
}

pub(crate) fn run_reports_index(
    args: &RootArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    report_cmd(context, reports_index(&args.root), |index| {
        crate::checked_println!("reports: {}", index.entries.len());
        for entry in &index.entries {
            crate::checked_println!(
                "{} kind={} required={} status={} entrypoint={} metadata={}",
                entry.report_id,
                entry.kind,
                entry.required,
                entry.status.as_deref().unwrap_or("missing"),
                to_forward_slash(&entry.entrypoint),
                to_forward_slash(&entry.metadata)
            );
            for missing in &entry.missing_paths {
                crate::checked_println!("missing: {}", to_forward_slash(missing));
            }
        }
        Ok(())
    })
}

pub(crate) fn run_reports_verify(
    args: &RootArgs,
    context: &CommandContext,
) -> Result<i32, CommandError> {
    report_cmd(context, reports_verify(&args.root), |result| {
        crate::checked_println!(
            "verified required reports: {}/{}",
            result.verified_count,
            result.required_count
        );
        Ok(())
    })
}
