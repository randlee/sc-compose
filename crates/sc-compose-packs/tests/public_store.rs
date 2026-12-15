use std::path::{Path, PathBuf};

use sc_compose_packs::{PackError, PackErrorKind, TemplateStore, load_examples, suggest};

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
        examples.get_template("anything").unwrap_err().kind(),
        PackErrorKind::InvalidName
    );
    assert_eq!(
        examples
            .add(Path::new("missing-source"), None)
            .unwrap_err()
            .kind(),
        PackErrorKind::InvalidName
    );
}

#[test]
fn collision_invalidates_every_example_lookup() {
    let root = tempfile::tempdir().unwrap();
    for name in ["duplicate.j2", "duplicate.html.j2", "unique.j2"] {
        std::fs::write(root.path().join(name), "hello").unwrap();
    }
    let store = TemplateStore::examples(root.path().into());
    let message = store.list().unwrap_err().to_string();
    let first = root.path().join("duplicate.html.j2").display().to_string();
    let second = root.path().join("duplicate.j2").display().to_string();
    assert!(
        message.find(&first).unwrap() < message.find(&second).unwrap(),
        "{message}"
    );
    assert_eq!(
        store.list().unwrap_err().kind(),
        sc_compose_packs::PackErrorKind::Collision
    );
    assert_eq!(
        store.get_example("unique").unwrap_err().kind(),
        sc_compose_packs::PackErrorKind::Collision
    );
    assert_eq!(
        store.get_example("missing").unwrap_err().kind(),
        sc_compose_packs::PackErrorKind::Collision
    );
}

#[cfg(unix)]
#[test]
fn symlink_loop_is_not_a_missing_store_or_pack() {
    use sc_composer::DiagnosticCode;
    let root = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink("loop", root.path().join("loop")).unwrap();
    let examples = TemplateStore::examples(root.path().join("loop"));
    assert_eq!(
        examples.list().unwrap_err().code(),
        DiagnosticCode::ErrConfigRead
    );
    assert_eq!(
        examples.get_example("name").unwrap_err().code(),
        DiagnosticCode::ErrConfigRead
    );
    let templates = TemplateStore::templates(root.path().into());
    assert_eq!(
        templates.list().unwrap_err().code(),
        DiagnosticCode::ErrConfigRead
    );
    let error = templates.get_template("loop").unwrap_err();
    assert_eq!(error.kind(), PackErrorKind::Io);
    assert_eq!(error.code(), DiagnosticCode::ErrConfigRead);
}

#[test]
fn recovery_distinguishes_collisions_missing_and_multiple_templates() {
    use sc_composer::RecoveryHintKind;
    let root = tempfile::tempdir().unwrap();
    let examples = root.path().join("examples");
    std::fs::create_dir(&examples).unwrap();
    for name in ["demo.j2", "demo.html.j2"] {
        std::fs::write(examples.join(name), "hello").unwrap();
    }
    let collision = TemplateStore::examples(examples).list().unwrap_err();
    let hints = collision.recovery_hints();
    assert!(
        matches!(&hints[0].kind, RecoveryHintKind::ReviewConfiguration { key } if key.contains("rename"))
    );
    let templates = root.path().join("templates");
    std::fs::create_dir_all(templates.join("empty")).unwrap();
    std::fs::create_dir_all(templates.join("many")).unwrap();
    std::fs::write(templates.join("many/a.j2"), "a").unwrap();
    std::fs::write(templates.join("many/b.j2"), "b").unwrap();
    let store = TemplateStore::templates(templates);
    let empty = store.get_template("empty").unwrap_err();
    let many = store.get_template("many").unwrap_err();
    assert!(matches!(empty, PackError::TemplateCount { count: 0, .. }));
    assert!(matches!(many, PackError::TemplateCount { count: 2, .. }));
    assert!(
        matches!(&empty.recovery_hints()[0].kind, RecoveryHintKind::ReviewConfiguration { key } if key.contains("add"))
    );
    assert!(
        matches!(&many.recovery_hints()[0].kind, RecoveryHintKind::ReviewConfiguration { key } if key.contains("one"))
    );
    assert_ne!(empty.recovery_hints(), many.recovery_hints());
}

#[test]
fn suggest_reuses_example_matcher_and_propagates_listing_error() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("hello.j2"), "hello").unwrap();
    let store = TemplateStore::examples(root.path().into());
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
    std::fs::write(root.path().join("hello.html.j2"), "collision").unwrap();
    assert_eq!(
        sc_compose_packs::suggest(&store, "helo")
            .unwrap_err()
            .kind(),
        sc_compose_packs::PackErrorKind::Collision
    );
}

#[cfg(unix)]
#[test]
fn template_import_rejects_nested_and_accepts_top_level_file_symlinks() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let outside = temp.path().join("outside.j2");
    std::fs::write(&outside, "outside secret").unwrap();
    let source = temp.path().join("source");
    std::fs::create_dir(&source).unwrap();
    symlink(&outside, source.join("linked.j2")).unwrap();
    let store_root = temp.path().join("store");
    let store = TemplateStore::templates(store_root.clone());
    assert_eq!(
        store.add(&source, Some("nested")).unwrap_err().kind(),
        PackErrorKind::InvalidName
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
    let root = tempfile::tempdir().unwrap();
    let store = TemplateStore::templates(root.path().join("store"));
    let source = root.path().join("source.j2");
    std::fs::write(&source, "hello").unwrap();
    store.add(&source, Some("existing")).unwrap();
    assert!(matches!(
        store.add(&source, Some("existing")),
        Err(PackError::AlreadyExists { .. })
    ));
    assert_eq!(
        store.get_template("../invalid").unwrap_err().kind(),
        PackErrorKind::InvalidName
    );
    let broken = store.source_dir.join("broken");
    std::fs::create_dir(&broken).unwrap();
    std::fs::write(broken.join("template.json"), "not json").unwrap();
    assert_eq!(
        store.get_template("broken").unwrap_err().kind(),
        PackErrorKind::Manifest
    );
}

#[test]
fn settings_select_template_and_example_store_roots() {
    use sc_compose_packs::{StoreKind, TemplateStore};
    let mut settings = sc_compose_config::Settings::builtin(std::path::Path::new("."), &[]);
    assert!(TemplateStore::from_settings(&settings, StoreKind::Templates).is_none());
    assert!(TemplateStore::from_settings(&settings, StoreKind::Examples).is_none());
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
