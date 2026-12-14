use anyhow::anyhow;
use sc_composer::{CompositionObserver, DiagnosticCode};

use crate::cli::{ListArgs, TemplatesAddArgs, TemplatesArgs};
use crate::commands::compose::execute_render;
use crate::commands::{
    pack_not_found_error, pack_not_renderable_error, print_pack_list, store_root_error,
    template_exists_error,
};
use crate::path_utils::to_forward_slash;
use crate::render_request::{build_named_request, read_block_pair};
use crate::{CommandError, print_json};
use sc_compose_packs::{AddError, GetTemplateError, TemplateStore};

fn templates_store(
    context: &crate::config_context::CommandContext,
) -> Result<TemplateStore, CommandError> {
    let root = crate::config_context::setting_path(
        context.settings.templates_dir.as_ref(),
        "platform user-data directory",
    )
    .map_err(|error| store_root_error(error, sc_compose_config::TEMPLATE_DIR_ENV))?;
    Ok(TemplateStore::templates(root))
}

pub(crate) fn run_templates_list(
    args: &ListArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let store = templates_store(context)?;
    let packs = store.list().map_err(|error| {
        CommandError::usage_with_code(error.into(), DiagnosticCode::ErrConfigParse)
    })?;
    print_pack_list(&packs, args.json, context).map_err(CommandError::usage)?;
    Ok(crate::exit_codes::SUCCESS)
}

pub(crate) fn run_templates_render(
    args: &TemplatesArgs,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let name = args
        .name
        .as_deref()
        .ok_or_else(|| CommandError::usage(anyhow!("missing template pack name")))?;
    let store = templates_store(context)?;
    let pack = match store.get_template(name) {
        Ok(Some(pack)) => pack,
        Ok(None) => {
            return Err(pack_not_found_error(
                "template",
                name,
                "sc-compose templates list",
            ));
        }
        Err(GetTemplateError::Parse(error)) => {
            return Err(CommandError::usage_with_code(
                error.into(),
                DiagnosticCode::ErrConfigParse,
            ));
        }
        Err(GetTemplateError::NotRenderable(error)) => {
            return Err(pack_not_renderable_error(error.into()));
        }
    };
    let mut request = build_named_request(
        &pack,
        &args.input,
        read_block_pair(&args.input, &args.render)?,
    )?;
    context.apply_roots(&mut request);
    execute_render(&request, &args.render, observer, context)
}

pub(crate) fn run_templates_add(
    args: &TemplatesAddArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let store = templates_store(context)?;
    let result = match store.add(&args.src, args.name.as_deref()) {
        Ok(result) => result,
        Err(AddError::AlreadyExists { destination }) => {
            return Err(template_exists_error(destination));
        }
        Err(AddError::Other(error)) => {
            return Err(CommandError::usage_with_code(
                error.into(),
                DiagnosticCode::ErrConfigParse,
            ));
        }
    };
    if args.json {
        print_json(
            Some(context),
            serde_json::json!({
                "name": result.name,
                "source": to_forward_slash(&result.source),
                "destination": to_forward_slash(&result.destination),
                "changed": result.changed,
            }),
            Vec::new(),
        )
        .map_err(CommandError::usage)?;
    } else {
        println!("{}", result.destination.display());
    }
    Ok(crate::exit_codes::SUCCESS)
}
