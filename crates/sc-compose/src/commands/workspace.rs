use crate::cli::InitArgs;
use crate::commands::emit;
use crate::observer_impl::CliObserver;
use crate::{CommandError, observability, print_diagnostic_messages};
use anyhow::{Result, anyhow};
use sc_composer::to_forward_slash;
use sc_composer::{DiagnosticCode, RecoveryHint, RecoveryHintKind};

pub(crate) fn run_init(
    args: &InitArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let canonical_root = std::fs::canonicalize(&args.root).map_err(|error| {
        CommandError::usage_with_code_and_hints(
            anyhow!(error).context(format!(
                "failed to canonicalize workspace root {}",
                args.root.display()
            )),
            DiagnosticCode::ErrConfigParse,
            vec![RecoveryHint::new(RecoveryHintKind::InspectPath {
                path: args.root.clone(),
            })],
        )
    })?;
    let prompts_dir_missing = !canonical_root.join(".prompts").exists();
    let planned_changes =
        sc_composer::planned_init_changes(&canonical_root).map_err(CommandError::compose)?;
    let result =
        sc_composer::init_workspace(&args.root, args.dry_run).map_err(CommandError::compose)?;
    let payload = if args.dry_run {
        serde_json::json!({
            "action": "init",
            "would_affect": crate::forward_slashes(&planned_changes),
            "changed": false,
            "would_change": !planned_changes.is_empty(),
            "skipped": planned_changes.is_empty(),
        })
    } else {
        serde_json::json!({
            "workspace_root": to_forward_slash(&canonical_root),
            "created_files": actual_init_created_files(
                prompts_dir_missing,
                result.gitignore_updated,
            ),
        })
    };
    let exit = if result.validation_passed {
        crate::exit_codes::SUCCESS
    } else {
        crate::exit_codes::VALIDATION_OR_RENDER_FAIL
    };
    emit(context, &payload, &result.recommendations, exit, || {
        if args.dry_run {
            for path in &planned_changes {
                crate::checked_println!("would_affect: {}", path.display());
            }
        } else {
            crate::checked_println!("workspace_root: {}", canonical_root.display());
        }
        print_diagnostic_messages(&result.recommendations)
    })
}

pub(crate) fn run_observability_health(
    observer: &mut CliObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let health = observer.health();
    let payload = serde_json::json!({ "logging": observability::health_json_value(&health) });
    emit(context, &payload, &[], crate::exit_codes::SUCCESS, || {
        observability::print_observability_health(&health)
    })
}

fn actual_init_created_files(prompts_dir_missing: bool, gitignore_updated: bool) -> Vec<String> {
    let mut created = Vec::new();
    if prompts_dir_missing {
        created.push(".prompts/".to_owned());
    }
    if gitignore_updated {
        created.push(".gitignore".to_owned());
    }
    created
}
