use crate::CommandError;
use crate::cli::{FrontmatterInitArgs, TemplateInitArgs};
use crate::commands::emit;
use sc_composer::to_forward_slash;

pub(crate) fn run_frontmatter_init(
    args: &FrontmatterInitArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let result =
        sc_composer::frontmatter_init(&args.file, args.force, args.dry_run).map_err(init_error)?;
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
    let pass_inputs = &context.passes;
    let init_passes = pass_inputs.iter().map(|pass| {
        sc_composer::TemplateInitPass::try_new(pass.pass_number, pass.vars.clone()).map_err(|_error| {
            let name = pass.vars.iter().find(|(name, _)| sc_composer::VariableName::new(name).is_err())
                .map_or("", |(name, _)| name.as_str());
            CommandError::new(sc_error::Error::argument("pass variable", "ASCII letters, digits, '.', '_' or '-'", name)
                .with_hint("review configuration: use variable names containing only ASCII letters, digits, ., _, or -"))
        })
    }).collect::<Result<Vec<_>, CommandError>>()?;

    let result = sc_composer::template_init(
        &args.file,
        &init_passes,
        sc_composer::TemplateInitOptions {
            force: args.force,
            dry_run: args.dry_run,
        },
    )
    .map_err(init_error)?;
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

fn init_error(error: sc_error::Error) -> CommandError {
    let error = if error.code() == sc_composer::codes::ERR_CONFIG_READONLY {
        error.with_hint("use --dry-run to inspect, --force to rewrite existing frontmatter")
    } else {
        error
    };
    CommandError::new(error).without_allowed_roots()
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
    emit(context, &payload, &[], crate::exit_codes::SUCCESS, || {
        if dry_run {
            crate::checked_println!("{text}");
        }
        Ok(())
    })
}
