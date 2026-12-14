pub(crate) mod bead;
pub(crate) mod compose;
pub(crate) mod dispatch;
pub(crate) mod examples;
pub(crate) mod extract;
pub(crate) mod help;
pub(crate) mod reports;
pub(crate) mod template_init;
pub(crate) mod template_lint;
pub(crate) mod templates;
pub(crate) mod verify;
pub(crate) mod workspace;

use anyhow::anyhow;
use sc_composer::{DiagnosticCode, RecoveryHint, RecoveryHintKind};

use crate::path_utils::to_forward_slash;
use crate::{CommandError, print_json};
use sc_compose_packs::TemplateMeta;

fn print_pack_list(
    packs: &[TemplateMeta],
    json: bool,
    context: &crate::config_context::CommandContext,
) -> anyhow::Result<()> {
    if json {
        print_json(
            Some(context),
            serde_json::json!({
                "packs": packs
                    .iter()
                    .map(|pack| serde_json::json!({
                        "name": pack.name,
                        "path": to_forward_slash(&pack.path),
                    }))
                    .collect::<Vec<_>>(),
            }),
            Vec::new(),
        )?;
    } else {
        for pack in packs {
            match (&pack.description, &pack.version) {
                (Some(description), Some(version)) => {
                    println!("{} - {} ({version})", pack.name, description);
                }
                (Some(description), None) => println!("{} - {}", pack.name, description),
                (None, Some(version)) => println!("{} ({version})", pack.name),
                (None, None) => println!("{}", pack.name),
            }
        }
    }
    Ok(())
}

fn pack_not_found_error(kind: &str, name: &str, list_command: &str) -> CommandError {
    CommandError::usage_with_code_and_hints(
        anyhow!("{kind} pack `{name}` was not found"),
        DiagnosticCode::ErrConfigPackNotFound,
        vec![RecoveryHint::new(RecoveryHintKind::RunCommand {
            command: list_command.to_owned(),
        })],
    )
}

fn store_root_error(error: anyhow::Error, env_var: &'static str) -> CommandError {
    CommandError::usage_with_code_and_hints(
        error,
        DiagnosticCode::ErrConfigParse,
        vec![RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
            key: format!("set {env_var}"),
        })],
    )
}

fn pack_error(error: sc_compose_packs::PackError) -> CommandError {
    let code = error.code();
    let hints = error.recovery_hints();
    CommandError::usage_with_code_and_hints(error.into(), code, hints)
}
