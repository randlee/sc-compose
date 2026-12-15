use crate::CommandError;
use sc_compose_packs::Example;
use sc_composer::to_forward_slash;

pub(super) fn print(
    packs: &[Example],
    context: &crate::config_context::CommandContext,
) -> Result<(), CommandError> {
    let payload = serde_json::json!({ "packs": packs.iter().map(|pack| {
        serde_json::json!({
            "name": pack.meta.name,
            "path": to_forward_slash(&pack.meta.path),
            "required_variables": pack.required_variables,
            "sample_vars": pack.sample_vars.as_deref().map(to_forward_slash),
        })
    }).collect::<Vec<_>>() });
    crate::commands::emit(context, &payload, &[], crate::exit_codes::SUCCESS, || {
        for pack in packs {
            crate::checked_println!("{}", pack.meta.name);
            if let Some(sample) = &pack.sample_vars {
                crate::checked_println!("  sample vars (--var-file): {}", to_forward_slash(sample));
            } else if let Some(required) = &pack.required_variables {
                let names = if required.is_empty() {
                    "none declared".into()
                } else {
                    required.join(", ")
                };
                crate::checked_println!("  required variables: {names}");
            } else {
                crate::checked_println!(
                    "  required variables: inspect {}",
                    to_forward_slash(&pack.meta.path)
                );
            }
        }
        Ok(())
    })
    .map(|_| ())
}
