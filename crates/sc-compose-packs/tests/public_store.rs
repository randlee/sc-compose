use std::path::{Path, PathBuf};

use sc_compose_packs::{AddError, GetTemplateError, TemplateStore, load_examples, nearest_example};

#[test]
fn explicit_example_root_supports_discovery_and_suggestions() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let store = TemplateStore::examples(root);
    let examples = load_examples(&store).expect("discover bundled examples");
    assert!(!examples.is_empty());
    let name = &examples[0].meta.name;
    assert_eq!(nearest_example(name, &examples), Some(name.as_str()));
    assert!(store.get_example(name).expect("lookup example").is_some());
}

#[test]
fn wrong_store_operations_return_errors_without_touching_the_filesystem() {
    let examples = TemplateStore::examples(PathBuf::from("missing-example-store"));
    let templates = TemplateStore::templates(PathBuf::from("missing-template-store"));
    templates
        .get_example("anything")
        .expect_err("wrong store kind must fail");
    assert!(matches!(
        examples.get_template("anything"),
        Err(GetTemplateError::Parse(_))
    ));
    assert!(matches!(
        examples.add(Path::new("missing-source"), None),
        Err(AddError::Other(_))
    ));
}
