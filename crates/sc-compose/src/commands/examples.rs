use anyhow::anyhow;
use sc_composer::{CompositionObserver, DiagnosticCode, RecoveryHint, RecoveryHintKind};

use crate::CommandError;
use crate::cli::{ExamplesArgs, ListArgs};
use crate::commands::compose::execute_render;
use crate::commands::{pack_not_found_error, pack_not_renderable_error, store_root_error};
use crate::render_request::{build_named_request, read_block_pair};
use sc_compose_packs::{TemplateStore, load_examples, nearest_example};

mod catalog;

fn examples_store(
    context: &crate::config_context::CommandContext,
) -> Result<TemplateStore, CommandError> {
    let root = crate::config_context::setting_path(
        context.settings.data_dir.as_ref(),
        "executable directory",
    )
    .map_err(|error| store_root_error(error, sc_compose_config::DATA_DIR_ENV))?;
    Ok(TemplateStore::examples(root.join("examples")))
}

pub(crate) fn run_examples_list(
    args: &ListArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let store = examples_store(context)?;
    let packs = load_examples(&store).map_err(|error| pack_not_renderable_error(error.into()))?;
    catalog::print(&packs, args.json, context).map_err(CommandError::usage)?;
    Ok(crate::exit_codes::SUCCESS)
}

pub(crate) fn run_examples_render(
    args: &ExamplesArgs,
    name: &str,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let store = examples_store(context)?;
    let pack = store
        .get_example(name)
        .map_err(|error| pack_not_renderable_error(error.into()))?
        .ok_or_else(|| example_not_found(&store, name))?;
    let mut request = build_named_request(
        &pack,
        &args.input,
        read_block_pair(&args.input, &args.render)?,
    )?;
    context.apply_roots(&mut request);
    execute_render(&request, &args.render, observer, context)
}

fn example_not_found(store: &TemplateStore, name: &str) -> CommandError {
    // Suggestions are best effort; a broken unrelated pack must not mask the
    // stable missing-pack diagnostic or its list recovery.
    let suggestion = load_examples(store)
        .ok()
        .and_then(|packs| nearest_example(name, &packs).map(str::to_owned));
    let Some(suggestion) = suggestion else {
        return pack_not_found_error("example", name, "sc-compose examples list");
    };
    CommandError::usage_with_code_and_hints(
        anyhow!("example pack `{name}` was not found; did you mean `{suggestion}`?"),
        DiagnosticCode::ErrConfigPackNotFound,
        vec![RecoveryHint::new(RecoveryHintKind::RunCommand {
            command: "sc-compose examples list".to_owned(),
        })],
    )
}
