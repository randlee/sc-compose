use sc_composer::{
    CompositionObserver, RecoveryHint, RecoveryHintKind, RecoveryHints, to_forward_slash,
};

use crate::CommandError;
use crate::cli::ExamplesArgs;
use crate::commands::compose::execute_render;
use crate::commands::pack_not_found_error;
use crate::render_request::{build_named_request, read_block_pair};
use sc_compose_packs::{StoreKind, TemplateStore, load_examples, suggest};

fn examples_store(
    context: &crate::config_context::CommandContext,
) -> Result<TemplateStore, CommandError> {
    TemplateStore::from_settings(&context.settings, StoreKind::Examples).ok_or_else(|| {
        CommandError::with_exit(
            sc_error::Error::internal("failed to determine executable directory")
                .with_hint("review configuration: set SC_COMPOSE_DATA_DIR")
                .with_detail(RecoveryHints(vec![RecoveryHint::new(
                    RecoveryHintKind::ReviewConfiguration {
                        key: "set SC_COMPOSE_DATA_DIR".into(),
                    },
                )])),
            crate::exit_codes::USAGE_FAIL,
        )
    })
}

pub(crate) fn run_examples_list(
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let store = examples_store(context)?;
    let packs = load_examples(&store)?;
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
}

pub(crate) fn run_examples_render(
    args: &ExamplesArgs,
    name: &str,
    observer: &mut dyn CompositionObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let store = examples_store(context)?;
    let pack = store
        .get_example(name)?
        .ok_or_else(|| example_not_found(&store, name))?;
    let mut request = build_named_request(&pack, &args.input, read_block_pair(&args.render)?)?;
    context.apply_roots(&mut request);
    execute_render(&request, &args.render, observer, context)
}

fn example_not_found(store: &TemplateStore, name: &str) -> CommandError {
    // Suggestions are best effort; a broken unrelated pack must not mask the
    // stable missing-pack diagnostic or its list recovery.
    let suggestion = suggest(store, name).ok().flatten();
    let Some(suggestion) = suggestion else {
        return pack_not_found_error("example", name, "sc-compose examples list");
    };
    let hint = RecoveryHint::new(RecoveryHintKind::RunCommand {
        command: "sc-compose examples list".into(),
    });
    CommandError::new(
        sc_composer::codes::err_config_pack_not_found(format!(
            "example pack `{name}` was not found; did you mean `{suggestion}`?"
        ))
        .with_hint(hint.to_string())
        .with_detail(RecoveryHints(vec![hint])),
    )
}

#[cfg(test)]
mod injected_settings_tests {
    #[test]
    fn missing_executable_directory_keeps_the_develop_config_error() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        std::fs::create_dir(root.join(".sc")).unwrap();
        let settings = sc_compose_config::load(&sc_compose_config::LoadContext {
            workspace_root: root.clone(),
            workspace_display_root: None,
            current_dir: root,
            home: None,
            exe_dir: None,
            environment: Vec::new(),
        });
        assert!(settings.data_dir.is_none());
        assert!(settings.warnings.is_empty());
        let context = crate::config_context::CommandContext {
            json: false,
            passes: Vec::new(),
            settings,
            enforced_root: std::path::PathBuf::new(),
            diagnostics: Vec::new(),
            prepared_bead: std::cell::RefCell::new(None),
        };
        let error = super::examples_store(&context).unwrap_err();
        assert_eq!(error.exit_code, crate::exit_codes::USAGE_FAIL);
        assert_eq!(error.error.code(), sc_error::standard::ERR_INTERNAL);
        assert!(
            matches!(&error.error.detail::<sc_composer::RecoveryHints>().unwrap().0[0].kind,
            sc_composer::RecoveryHintKind::ReviewConfiguration { key }
                if key == "set SC_COMPOSE_DATA_DIR")
        );
        let document: serde_json::Value = serde_json::from_str(&error.error.to_json()).unwrap();
        assert_eq!(document["code"], "ERR_INTERNAL");
    }
}
