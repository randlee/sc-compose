pub(crate) mod bead;
pub(crate) mod compose;
pub(crate) mod dispatch;
pub(crate) mod examples;
pub(crate) mod extract;
pub(crate) mod help;
pub(crate) mod reports;
pub(crate) mod template_init;
pub(crate) mod templates;
pub(crate) mod verify;
pub(crate) mod workspace;

use sc_composer::{RecoveryHint, RecoveryHintKind, RecoveryHints};

use crate::{CommandError, print_json};
use sc_compose_packs::TemplateMeta;
use sc_composer::to_forward_slash;
use serde::Serialize;

/// Prints `payload` as the `--json` envelope, or runs `text` for human output, then returns `exit`.
///
/// `warnings` ride in the envelope only; `text` prints any human-facing warnings itself.
pub(crate) fn emit<P: Serialize>(
    context: &crate::config_context::CommandContext,
    payload: &P,
    warnings: &[sc_composer::Diagnostic],
    exit: i32,
    text: impl FnOnce() -> Result<(), CommandError>,
) -> Result<i32, CommandError> {
    emit_with(context, || Ok(payload), warnings, exit, text)
}

pub(crate) fn emit_with<P: Serialize>(
    context: &crate::config_context::CommandContext,
    payload: impl FnOnce() -> Result<P, CommandError>,
    warnings: &[sc_composer::Diagnostic],
    exit: i32,
    text: impl FnOnce() -> Result<(), CommandError>,
) -> Result<i32, CommandError> {
    if context.json {
        print_json(Some(context), payload()?, warnings.to_vec())?;
    } else {
        text()?;
    }
    Ok(exit)
}

fn print_pack_list(
    packs: &[TemplateMeta],
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let payload = serde_json::json!({
        "packs": packs.iter().map(|pack| serde_json::json!({
            "name": pack.name, "path": to_forward_slash(&pack.path),
        })).collect::<Vec<_>>(),
    });
    emit(context, &payload, &[], crate::exit_codes::SUCCESS, || {
        for pack in packs {
            let mut line = pack.name.clone();
            if let Some(description) = &pack.description {
                line = format!("{line} - {description}");
            }
            if let Some(version) = &pack.version {
                line = format!("{line} ({version})");
            }
            crate::checked_println!("{line}");
        }
        Ok(())
    })
}

fn pack_not_found_error(kind: &str, name: &str, list_command: &str) -> CommandError {
    let hint = RecoveryHint::new(RecoveryHintKind::RunCommand {
        command: list_command.to_owned(),
    });
    CommandError::new(
        sc_composer::codes::err_config_pack_not_found(format!(
            "{kind} pack `{name}` was not found"
        ))
        .with_hint(hint.to_string())
        .with_detail(RecoveryHints(vec![hint])),
    )
}

fn store_root_error(error: impl std::fmt::Display, env_var: &'static str) -> CommandError {
    let hint = RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
        key: format!("set {env_var}"),
    });
    CommandError::new(
        sc_error::Error::argument(env_var, "a directory path", "unavailable")
            .with_message(error)
            .with_hint(hint.to_string())
            .with_detail(RecoveryHints(vec![hint])),
    )
}
