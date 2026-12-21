//! Pack failures retain the real typed recovery-hint payloads.

use sc_compose_packs::TemplateStore;
use sc_composer::{RecoveryHintKind, RecoveryHints};
use sc_error::Detail;
use serde_json::{Value, json};

fn payload(error: &sc_error::Error) -> Value {
    let hints = error
        .detail::<RecoveryHints>()
        .expect("structured recovery hints");
    let (key, value) = <RecoveryHints as Detail>::field(hints);
    assert_eq!(key, "hint_kinds");
    serde_json::from_str(&value.to_json()).unwrap()
}

#[test]
fn review_detail_keeps_configuration_key_from_invalid_pack() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("empty")).unwrap();
    let store = TemplateStore::templates(root.path().to_owned());
    let error = store.get_template("empty").unwrap_err();
    assert_eq!(
        payload(&error),
        json!([{
            "kind": "review_configuration", "key": "add a root .j2 file",
        }])
    );
}

#[test]
fn original_hints_detail_keeps_destination_and_repair_key() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source.j2");
    std::fs::write(&source, "source").unwrap();
    let store_root = root.path().join("templates");
    let destination = store_root.join("existing");
    std::fs::create_dir_all(&destination).unwrap();
    let error = TemplateStore::templates(store_root)
        .add(&source, Some("existing"))
        .unwrap_err();
    let hints = error.detail::<RecoveryHints>().unwrap();
    assert!(
        matches!(&hints.0[0].kind, RecoveryHintKind::InspectPath { path } if path == &destination)
    );
    assert_eq!(
        payload(&error),
        json!([
            {"kind": "inspect_path", "path": destination.to_string_lossy()},
            {"kind": "review_configuration", "key": "delete the existing template or use a different name"},
        ])
    );
}
