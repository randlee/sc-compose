use crate::path_utils::to_forward_slash;
use anyhow::Result;
use sc_compose_packs::Example;

pub(super) fn print(
    packs: &[Example],
    json: bool,
    context: &crate::config_context::CommandContext,
) -> Result<()> {
    if json {
        crate::print_json(
            Some(context),
            serde_json::json!({ "packs": packs.iter().map(|pack| {
            serde_json::json!({
                "name": pack.meta.name,
                "path": to_forward_slash(&pack.meta.path),
                "required_variables": pack.required_variables,
                "sample_vars": pack.sample_vars.as_deref().map(to_forward_slash),
            })
        }).collect::<Vec<_>>() }),
            Vec::new(),
        )?;
    } else {
        for pack in packs {
            println!("{}", pack.meta.name);
            if let Some(sample) = &pack.sample_vars {
                println!("  sample vars (--var-file): {}", to_forward_slash(sample));
            } else if let Some(required) = &pack.required_variables {
                let names = if required.is_empty() {
                    "none declared".into()
                } else {
                    required.join(", ")
                };
                println!("  required variables: {names}");
            } else {
                println!(
                    "  required variables: inspect {}",
                    to_forward_slash(&pack.meta.path)
                );
            }
        }
    }
    Ok(())
}
