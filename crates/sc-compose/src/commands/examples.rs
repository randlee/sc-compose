use anyhow::anyhow;
use sc_composer::{
    CompositionObserver, DiagnosticCode, RecoveryHint, RecoveryHintKind, to_forward_slash,
};

use crate::CommandError;
use crate::cli::ExamplesArgs;
use crate::commands::compose::execute_render;
use crate::commands::{pack_error, pack_not_found_error, store_root_error};
use crate::render_request::{build_named_request, read_block_pair};
use sc_compose_packs::{StoreKind, TemplateStore, load_examples, suggest};

fn examples_store(
    context: &crate::config_context::CommandContext,
) -> Result<TemplateStore, CommandError> {
    TemplateStore::from_settings(&context.settings, StoreKind::Examples).ok_or_else(|| {
        store_root_error(
            anyhow!("failed to determine executable directory"),
            sc_compose_config::DATA_DIR_ENV,
        )
    })
}

pub(crate) fn run_examples_list(
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let store = examples_store(context)?;
    let packs = load_examples(&store).map_err(pack_error)?;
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
        .get_example(name)
        .map_err(pack_error)?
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
    CommandError::coded_with_hints(
        anyhow!("example pack `{name}` was not found; did you mean `{suggestion}`?"),
        DiagnosticCode::ErrConfigPackNotFound,
        vec![RecoveryHint::new(RecoveryHintKind::RunCommand {
            command: "sc-compose examples list".to_owned(),
        })],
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
            diagnostics: Vec::new(),
            prepared_bead: std::cell::RefCell::new(None),
        };
        let error = super::examples_store(&context).unwrap_err();
        assert_eq!(error.exit_code, crate::exit_codes::USAGE_FAIL);
        assert_eq!(
            error.diagnostic_code,
            Some(sc_composer::DiagnosticCode::ErrConfigParse)
        );
        assert!(matches!(&error.recovery_hints[0].kind,
            sc_composer::RecoveryHintKind::ReviewConfiguration { key }
                if key == "set SC_COMPOSE_DATA_DIR"));
        let envelope: serde_json::Value = serde_json::from_str(
            &serde_json::to_string_pretty(&sc_composer::DiagnosticEnvelope::new(
                serde_json::json!({}),
                error.diagnostics,
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(envelope["diagnostics"][0]["code"], "ERR_CONFIG_PARSE");
    }
}
