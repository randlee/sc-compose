use sc_composer::{DiagnosticCode, RecoveryHint, RecoveryHintKind};

use crate::cli::{FrontmatterInitArgs, TemplateInitArgs};
use crate::{CommandError, print_json};
use sc_composer::to_forward_slash;

macro_rules! dry_run_payload {
    ($action:literal, $result:expr) => {
        serde_json::json!({
            "action": $action,
            "would_affect": [to_forward_slash(&$result.target_path)],
            "changed": $result.changed,
            "would_change": $result.would_change,
            "skipped": !$result.would_change,
            "vars": $result.discovered_variables,
        })
    };
}

pub(crate) fn run_frontmatter_init(
    args: &FrontmatterInitArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let result = sc_composer::frontmatter_init(&args.file, args.force, args.dry_run)
        .map_err(CommandError::compose)?;
    if context.json && args.dry_run {
        print_json(
            Some(context),
            dry_run_payload!("frontmatter-init", result),
            Vec::new(),
        )
        .map_err(CommandError::usage)?;
    } else if context.json {
        print_json_frontmatter_init(&result, context).map_err(CommandError::usage)?;
    } else if args.dry_run {
        println!("{}", result.frontmatter_text);
    }
    Ok(crate::exit_codes::SUCCESS)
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
    if context.json && args.dry_run {
        print_json(
            Some(context),
            dry_run_payload!("template-init", result),
            Vec::new(),
        )
        .map_err(CommandError::usage)?;
    } else if context.json {
        print_json(
            Some(context),
            serde_json::json!({
                "template_path": to_forward_slash(&result.target_path),
                "template_added": result.changed,
                "would_change": result.would_change,
                "vars": result.discovered_variables,
            }),
            Vec::new(),
        )
        .map_err(CommandError::usage)?;
    } else if args.dry_run {
        println!("{}", result.template_text);
    }

    Ok(crate::exit_codes::SUCCESS)
}

fn print_json_frontmatter_init(
    result: &sc_composer::FrontmatterInitResult,
    context: &crate::config_context::CommandContext,
) -> anyhow::Result<()> {
    let payload = serde_json::json!({
        "template_path": to_forward_slash(&result.target_path),
        "frontmatter_added": result.changed,
        "would_change": result.would_change,
        "vars": result.discovered_variables,
    });
    print_json(Some(context), payload, Vec::new())
}
