use anyhow::anyhow;
use sc_composer::CompositionObserver;

use crate::cli::{TemplatesAddArgs, TemplatesArgs};
use crate::commands::compose::execute_render;
use crate::commands::{pack_error, pack_not_found_error, print_pack_list, store_root_error};
use crate::render_request::{build_named_request, read_block_pair};
use crate::{CommandError, print_json};
use sc_compose_packs::{GetTemplateError, TemplateStore};
use sc_composer::to_forward_slash;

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
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let store = templates_store(context)?;
    let packs = store.list().map_err(pack_error)?;
    print_pack_list(&packs, context.json, context).map_err(CommandError::render_write)?;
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
        Err(GetTemplateError::Parse(error) | GetTemplateError::NotRenderable(error)) => {
            return Err(pack_error(error));
        }
    };
    let mut request = build_named_request(&pack, &args.input, read_block_pair(&args.render)?)?;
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
        Err(error) => return Err(pack_error(error.into_pack_error())),
    };
    if context.json {
        print_json(
            Some(context),
            serde_json::json!({
                "name": result.name,
                "source": to_forward_slash(&result.source),
                "destination": to_forward_slash(&result.destination),
                "changed": result.changed,
            }),
            Vec::new(),
        )?;
    } else {
        crate::checked_println!("{}", result.destination.display());
    }
    Ok(crate::exit_codes::SUCCESS)
}

#[cfg(test)]
mod injected_settings_tests {
    #[test]
    fn missing_platform_data_directory_keeps_the_develop_config_error() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        std::fs::create_dir(root.join(".sc")).unwrap();
        let settings = sc_compose_config::load(&sc_compose_config::LoadContext {
            workspace_root: root.clone(),
            workspace_display_root: None,
            current_dir: Some(root),
            home: None,
            exe_dir: None,
            environment: Vec::new(),
        });
        assert!(settings.templates_dir.is_none());
        assert!(settings.warnings.is_empty());
        let context = crate::config_context::CommandContext {
            json: false,
            passes: Ok(Vec::new()),
            settings,
            diagnostics: Vec::new(),
            prepared_bead: std::cell::RefCell::new(None),
        };
        let error = super::templates_store(&context).unwrap_err();
        assert_eq!(error.exit_code, crate::exit_codes::USAGE_FAIL);
        assert_eq!(
            error.diagnostic_code,
            Some(sc_composer::DiagnosticCode::ErrConfigParse)
        );
        assert!(matches!(&error.recovery_hints[0].kind,
            sc_composer::RecoveryHintKind::ReviewConfiguration { key }
                if key == "set SC_COMPOSE_TEMPLATE_DIR"));
        let envelope: serde_json::Value = serde_json::from_str(
            &crate::json_output::serialize(serde_json::json!({}), error.diagnostics).unwrap(),
        )
        .unwrap();
        assert_eq!(envelope["diagnostics"][0]["code"], "ERR_CONFIG_PARSE");
    }
}
