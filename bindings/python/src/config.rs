//! Configuration adapter for Python read operations.

use pyo3::prelude::*;
use sc_composer::{ComposePolicy, ConfiningRoot};

use crate::errors::compose_error_to_pyerr;

pub(crate) fn apply_config(
    py: Python<'_>,
    root: &ConfiningRoot,
    policy: &mut ComposePolicy,
) -> PyResult<()> {
    let settings = sc_compose_config::load_from(root.as_path()).map_err(compose_error_to_pyerr)?;
    warn_all(py, &settings.warnings)?;
    apply_settings(settings, policy);
    Ok(())
}

fn apply_settings(settings: sc_compose_config::Settings, policy: &mut ComposePolicy) {
    policy.resolver_policy.skipped_roots = settings
        .skipped_roots()
        .into_iter()
        .map(|root| sc_composer::SkippedRoot {
            name: root.name,
            reason: root.reason,
        })
        .collect();
    for root in settings.allowed_roots {
        policy
            .resolver_policy
            .root_labels
            .entry(root.path.clone())
            .or_insert(sc_composer::RootLabel {
                name: root.name,
                display_path: root.display_path,
                source: root.source.to_string(),
            });
        policy
            .allowed_roots
            .push(ConfiningRoot::from_path_buf(root.path));
    }
}

pub(crate) fn warn_all(
    py: Python<'_>,
    warnings: &[sc_compose_config::ConfigWarning],
) -> PyResult<()> {
    let module = py.import("warnings")?;
    for warning in warnings {
        module.call_method1("warn", (warning.coded_message(),))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn settings_copy_preserves_roots_in_the_escape_document() {
        use sc_compose_config::{AllowedRoot, ConfigWarning, SettingSource, Settings};
        use sc_composer::{ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot};
        use std::collections::BTreeMap;

        let directory = crate::fs_fixture::temp_root("python-config-escape-details");
        let root = directory.join("work");
        let peer = directory.join("peer");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(&peer).unwrap();
        std::fs::write(directory.join("outside.md"), "secret").unwrap();
        std::fs::write(root.join("template.md.j2"), "@<../outside.md>\n").unwrap();
        let source = SettingSource::User(directory.join("config.toml"));
        let warning = ConfigWarning::RootMissing {
            name: "missing".to_owned(),
            path: directory.join("absent"),
            source: source.clone(),
        };
        let mut settings = Settings::builtin(&root, &[]);
        settings.allowed_roots.push(AllowedRoot {
            name: "peer".to_owned(),
            path: peer.canonicalize().unwrap(),
            display_path: peer.clone(),
            source: source.clone(),
        });
        settings.allowed_roots.push(AllowedRoot {
            name: "later-label-must-not-win".to_owned(),
            path: peer.canonicalize().unwrap(),
            display_path: peer.join("."),
            source: SettingSource::BuiltIn,
        });
        settings.warnings.push(warning.clone());
        let mut policy = ComposePolicy::default();
        super::apply_settings(settings, &mut policy);
        let request = ComposeRequest {
            runtime: None,
            root: ConfiningRoot::new(&root).unwrap(),
            mode: ComposeMode::File {
                template_path: "template.md.j2".into(),
            },
            vars_input: BTreeMap::new(),
            vars_env: BTreeMap::new(),
            vars_defaults: BTreeMap::new(),
            guidance_block: None,
            user_prompt: None,
            policy,
        };
        let error = sc_composer::compose(&request).unwrap_err();
        assert_eq!(error.code(), sc_composer::codes::ERR_INCLUDE_ESCAPE);
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(
            document["details"]["allowed_roots"],
            serde_json::json!([
                {"name": "root", "path": root.canonicalize().unwrap(), "source": "enforced root"},
                {"name": "peer", "path": peer, "source": source.to_string()},
            ])
        );
        assert_eq!(
            document["details"]["skipped_roots"],
            serde_json::json!([
                {"name": "missing", "reason": warning.to_string()},
            ])
        );
        assert!(!error.message().contains("Allowed roots"));
    }
}
