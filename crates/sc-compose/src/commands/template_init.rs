use sc_composer::{DiagnosticCode, RecoveryHint, RecoveryHintKind};

use crate::cli::{FrontmatterInitArgs, TemplateInitArgs};
use crate::{CommandError, print_json};
use sc_composer::to_forward_slash;

pub(crate) fn run_frontmatter_init(
    args: &FrontmatterInitArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let result = sc_composer::frontmatter_init(&args.file, args.force, args.dry_run)
        .map_err(CommandError::compose)?;
    present_init(
        ("frontmatter-init", "frontmatter_added"),
        (
            &result.target_path,
            result.changed,
            result.would_change,
            &result.discovered_variables,
        ),
        &result.frontmatter_text,
        args.dry_run,
        context,
    )
}

pub(crate) fn run_template_init(
    args: &TemplateInitArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let pass_inputs = context.pass_inputs()?;
    let init_passes = pass_inputs
        .iter()
        .map(|pass| sc_composer::TemplateInitPass::try_new(pass.pass_number, pass.vars.clone())
            .map_err(|error| CommandError::usage_with_code_and_hints(error.into(), DiagnosticCode::ErrConfigParse,
                vec![RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
                    key: "use variable names containing only ASCII letters, digits, ., _, or -".to_owned(),
                })])))
        .collect::<Result<Vec<_>, CommandError>>()?;

    let result = sc_composer::template_init(
        &args.file,
        &init_passes,
        sc_composer::TemplateInitOptions {
            force: args.force,
            dry_run: args.dry_run,
        },
    )
    .map_err(CommandError::compose)?;
    present_init(
        ("template-init", "template_added"),
        (
            &result.target_path,
            result.changed,
            result.would_change,
            &result.discovered_variables,
        ),
        &result.template_text,
        args.dry_run,
        context,
    )
}

fn present_init(
    (action, added_key): (&str, &str),
    (target, changed, would_change, vars): (
        &std::path::Path,
        bool,
        bool,
        &[sc_composer::VariableName],
    ),
    text: &str,
    dry_run: bool,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if context.json {
        let payload = if dry_run {
            serde_json::json!({
                "action": action, "would_affect": [to_forward_slash(target)],
                "changed": changed, "would_change": would_change,
                "skipped": !would_change, "vars": vars,
            })
        } else {
            serde_json::json!({
                "template_path": to_forward_slash(target), (added_key): changed,
                "would_change": would_change, "vars": vars,
            })
        };
        print_json(Some(context), payload, Vec::new())?;
    } else if dry_run {
        crate::checked_println!("{text}");
    }
    Ok(crate::exit_codes::SUCCESS)
}
