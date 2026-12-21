use std::path::{Path, PathBuf};

#[path = "../../test-support/fs_fixture.rs"]
mod fs_fixture;
use fs_fixture::temp_root;
use sc_compose_packs::{TemplateStore, load_examples, suggest};

#[test]
fn explicit_example_root_supports_discovery_and_suggestions() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let store = TemplateStore::examples(root);
    let examples = load_examples(&store).expect("discover bundled examples");
    assert!(!examples.is_empty());
    let name = &examples[0].meta.name;
    assert_eq!(
        suggest(&store, name).unwrap().as_deref(),
        Some(name.as_str())
    );
    assert!(store.get_example(name).expect("lookup example").is_some());
}

#[test]
fn wrong_store_operations_return_errors_without_touching_the_filesystem() {
    let examples = TemplateStore::examples(PathBuf::from("missing-example-store"));
    let templates = TemplateStore::templates(PathBuf::from("missing-template-store"));
    templates
        .get_example("anything")
        .expect_err("wrong store kind must fail");
    assert_eq!(
        examples.get_template("anything").unwrap_err().code(),
        sc_error::standard::ERR_ARGUMENT
    );
    assert_eq!(
        examples
            .add(Path::new("missing-source"), None)
            .unwrap_err()
            .code(),
        sc_error::standard::ERR_ARGUMENT
    );
}

#[test]
fn collision_invalidates_every_example_lookup() {
    let root = temp_root("public-store-collision");
    for name in ["duplicate.j2", "duplicate.html.j2", "unique.j2"] {
        std::fs::write(root.join(name), "hello").unwrap();
    }
    let store = TemplateStore::examples(root.to_path_buf());
    let message = store.list().unwrap_err().to_string();
    let first = root.join("duplicate.html.j2").display().to_string();
    let second = root.join("duplicate.j2").display().to_string();
    assert!(
        message.find(&first).unwrap() < message.find(&second).unwrap(),
        "{message}"
    );
    assert_eq!(
        store.list().unwrap_err().code(),
        sc_composer::codes::ERR_CONFIG_PACK_NOT_RENDERABLE
    );
    assert_eq!(
        store.get_example("unique").unwrap_err().code(),
        sc_composer::codes::ERR_CONFIG_PACK_NOT_RENDERABLE
    );
    assert_eq!(
        store.get_example("missing").unwrap_err().code(),
        sc_composer::codes::ERR_CONFIG_PACK_NOT_RENDERABLE
    );
}

#[cfg(unix)]
#[test]
fn symlink_loop_is_not_a_missing_store_or_pack() {
    let root = temp_root("pack-test");
    std::os::unix::fs::symlink("loop", root.join("loop")).unwrap();
    let examples = TemplateStore::examples(root.join("loop"));
    assert_eq!(
        examples.list().unwrap_err().code(),
        sc_error::standard::ERR_IO
    );
    assert_eq!(
        examples.get_example("name").unwrap_err().code(),
        sc_error::standard::ERR_IO
    );
    let templates = TemplateStore::templates(root.to_path_buf());
    assert_eq!(
        templates.list().unwrap_err().code(),
        sc_error::standard::ERR_IO
    );
    let error = templates.get_template("loop").unwrap_err();
    assert_eq!(error.code(), sc_error::standard::ERR_IO);
    assert_eq!(error.code(), sc_error::standard::ERR_IO);
}

#[test]
fn recovery_distinguishes_collisions_missing_and_multiple_templates() {
    use sc_composer::{RecoveryHintKind, codes};
    let root = temp_root("pack-test");
    let examples = root.join("examples");
    std::fs::create_dir(&examples).unwrap();
    for name in ["demo.j2", "demo.html.j2"] {
        std::fs::write(examples.join(name), "hello").unwrap();
    }
    let collision = TemplateStore::examples(examples).list().unwrap_err();
    assert_eq!(
        collision.fields().hints,
        [
            "review configuration: rename one colliding example".to_owned(),
            codes::ERR_CONFIG_PACK_NOT_RENDERABLE.hint().to_owned(),
        ]
    );
    let hints = sc_composer::recovery_hints(&collision);
    assert!(
        matches!(&hints[0].kind, RecoveryHintKind::ReviewConfiguration { key } if key.contains("rename"))
    );
    let templates = root.join("templates");
    std::fs::create_dir_all(templates.join("empty")).unwrap();
    std::fs::create_dir_all(templates.join("many")).unwrap();
    std::fs::write(templates.join("many/a.j2"), "a").unwrap();
    std::fs::write(templates.join("many/b.j2"), "b").unwrap();
    let store = TemplateStore::templates(templates);
    let empty = store.get_template("empty").unwrap_err();
    let many = store.get_template("many").unwrap_err();
    assert_eq!(empty.code(), codes::ERR_CONFIG_PACK_NOT_RENDERABLE);
    assert_eq!(many.code(), codes::ERR_CONFIG_PACK_NOT_RENDERABLE);
    assert!(
        matches!(&sc_composer::recovery_hints(&empty)[0].kind, RecoveryHintKind::ReviewConfiguration { key } if key.contains("add"))
    );
    assert!(
        matches!(&sc_composer::recovery_hints(&many)[0].kind, RecoveryHintKind::ReviewConfiguration { key } if key.contains("one"))
    );
    assert_ne!(
        sc_composer::recovery_hints(&empty),
        sc_composer::recovery_hints(&many)
    );
}

#[test]
fn suggest_reuses_example_matcher_and_propagates_listing_error() {
    let root = temp_root("pack-test");
    std::fs::write(root.join("hello.j2"), "hello").unwrap();
    let store = TemplateStore::examples(root.to_path_buf());
    assert_eq!(
        sc_compose_packs::suggest(&store, "helo")
            .unwrap()
            .as_deref(),
        Some("hello")
    );
    assert_eq!(
        sc_compose_packs::suggest(&store, "completely-different").unwrap(),
        None
    );
    std::fs::write(root.join("hello.html.j2"), "collision").unwrap();
    assert_eq!(
        sc_compose_packs::suggest(&store, "helo")
            .unwrap_err()
            .code(),
        sc_composer::codes::ERR_CONFIG_PACK_NOT_RENDERABLE
    );
}

#[cfg(unix)]
#[test]
fn template_import_rejects_nested_and_accepts_top_level_file_symlinks() {
    use std::os::unix::fs::symlink;
    let temp = temp_root("pack-test");
    let outside = temp.join("outside.j2");
    std::fs::write(&outside, "outside secret").unwrap();
    let source = temp.join("source");
    std::fs::create_dir(&source).unwrap();
    symlink(&outside, source.join("linked.j2")).unwrap();
    let store_root = temp.join("store");
    let store = TemplateStore::templates(store_root.clone());
    assert_eq!(
        store.add(&source, Some("nested")).unwrap_err().code(),
        sc_error::standard::ERR_ARGUMENT
    );
    assert!(!store_root.join("nested").exists());
    let imported = store
        .add(&source.join("linked.j2"), Some("direct"))
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(imported.destination.join("outside.j2")).unwrap(),
        "outside secret"
    );
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "outside secret");
}

#[test]
fn store_operations_preserve_specific_error_classifications() {
    let root = temp_root("pack-test");
    let store = TemplateStore::templates(root.join("store"));
    let source = root.join("source.j2");
    std::fs::write(&source, "hello").unwrap();
    store.add(&source, Some("existing")).unwrap();
    let existing = store.add(&source, Some("existing")).unwrap_err();
    assert_eq!(
        existing.code(),
        sc_composer::codes::ERR_CONFIG_TEMPLATE_EXISTS
    );
    assert_eq!(
        existing.code(),
        sc_composer::codes::ERR_CONFIG_TEMPLATE_EXISTS
    );
    assert!(matches!(
        &sc_composer::recovery_hints(&existing)[0].kind,
        sc_composer::RecoveryHintKind::InspectPath { path } if path == &store.source_dir.join("existing")
    ));
    assert_eq!(
        store.get_template("../invalid").unwrap_err().code(),
        sc_error::standard::ERR_ARGUMENT
    );
    let broken = store.source_dir.join("broken");
    std::fs::create_dir(&broken).unwrap();
    std::fs::write(broken.join("template.json"), "not json").unwrap();
    assert_eq!(
        store.get_template("broken").unwrap_err().code(),
        sc_composer::codes::ERR_CONFIG_PARSE
    );
}

#[test]
fn settings_select_template_and_example_store_roots() {
    use sc_compose_packs::{StoreKind, TemplateStore};
    let mut settings = sc_compose_config::Settings::builtin(std::path::Path::new("."), &[]);
    for (kind, env_var, message) in [
        (
            StoreKind::Templates,
            sc_compose_config::TEMPLATE_DIR_ENV,
            "failed to determine platform user-data directory",
        ),
        (
            StoreKind::Examples,
            sc_compose_config::DATA_DIR_ENV,
            "failed to determine executable directory",
        ),
    ] {
        let error = TemplateStore::from_settings(&settings, kind).unwrap_err();
        assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
        assert_eq!(error.message(), message);
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(
            document["details"]["argument"],
            serde_json::json!({
                "name": env_var, "expected": "a directory path", "given": "unavailable"
            })
        );
        assert_eq!(
            error.fields().hints,
            [
                format!("review configuration: set {env_var}"),
                format!("Pass `{env_var}` as a directory path."),
            ]
        );
        assert!(matches!(
            &sc_composer::recovery_hints(&error)[0].kind,
            sc_composer::RecoveryHintKind::ReviewConfiguration { key } if key == &format!("set {env_var}")
        ));
    }
    settings.templates_dir = Some("templates-root".into());
    settings.data_dir = Some("data-root".into());
    assert_eq!(
        TemplateStore::from_settings(&settings, StoreKind::Templates)
            .unwrap()
            .source_dir,
        std::path::Path::new("templates-root")
    );
    assert_eq!(
        TemplateStore::from_settings(&settings, StoreKind::Examples)
            .unwrap()
            .source_dir,
        std::path::Path::new("data-root/examples")
    );
}

#[test]
fn config_parse_from_a_file_carries_a_path() {
    let root = temp_root("pack-manifest-parse-path");
    let pack = root.join("broken");
    std::fs::create_dir(&pack).unwrap();
    std::fs::write(pack.join("main.j2"), "body").unwrap();
    let manifest = pack.join("template.json");
    let store = TemplateStore::templates(root.to_path_buf());
    std::fs::write(&manifest, "{").unwrap();
    let error = store.get_template("broken").unwrap_err();
    assert_eq!(error.code(), sc_composer::codes::ERR_CONFIG_PARSE);
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(
        document["details"]["path"],
        manifest.to_string_lossy().as_ref()
    );
}

#[test]
fn semantic_manifest_name_error_keeps_library_argument_and_file_path() {
    let root = temp_root("pack-manifest-semantic-path");
    let pack = root.join("broken");
    std::fs::create_dir(&pack).unwrap();
    std::fs::write(pack.join("main.j2"), "body").unwrap();
    let manifest = pack.join("template.json");
    std::fs::write(&manifest, r#"{"input_defaults":{"bad key":null}}"#).unwrap();
    let error = TemplateStore::templates(root.to_path_buf())
        .get_template("broken")
        .unwrap_err();
    assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
    let original = sc_composer::VariableName::new("bad key")
        .unwrap_err()
        .with_field("path", manifest.as_path());
    assert_eq!(error.to_json(), original.to_json());
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(
        document["details"]["path"],
        manifest.to_string_lossy().as_ref()
    );
    assert_eq!(
        document["details"]["argument"],
        serde_json::json!({
            "name": "variable name",
            "expected": "a non-empty name containing only ASCII letters, digits, '.', '_' or '-'",
            "given": "bad key",
        })
    );
}

#[test]
fn pack_refusal_fields_keep_occurrence_and_catalog_hints() {
    use sc_composer::{RecoveryHintKind, codes};

    let root = temp_root("pack-refusal-hints");
    let store_root = root.join("templates");
    std::fs::create_dir_all(store_root.join("empty")).unwrap();
    let store = TemplateStore::templates(store_root.clone());
    let empty = store.get_template("empty").unwrap_err();
    assert_eq!(
        empty.fields().hints,
        [
            "review configuration: add a root .j2 file".to_owned(),
            codes::ERR_CONFIG_PACK_NOT_RENDERABLE.hint().to_owned(),
        ]
    );
    assert!(matches!(
        &sc_composer::recovery_hints(&empty)[0].kind,
        RecoveryHintKind::ReviewConfiguration { key } if key == "add a root .j2 file"
    ));

    let source = root.join("source.j2");
    std::fs::write(&source, "hello").unwrap();
    let exists = store.add(&source, Some("empty")).unwrap_err();
    let destination = store_root.join("empty");
    assert_eq!(
        exists.fields().hints,
        [
            format!("inspect {}", destination.display()),
            "review configuration: delete the existing template or use a different name".to_owned(),
            codes::ERR_CONFIG_TEMPLATE_EXISTS.hint().to_owned(),
        ]
    );
    let typed = sc_composer::recovery_hints(&exists);
    assert_eq!(typed.len(), 2);
    assert!(
        matches!(&typed[0].kind, RecoveryHintKind::InspectPath { path } if path == &destination)
    );
}
