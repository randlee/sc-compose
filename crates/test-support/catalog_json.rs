//! JSON serialization and immutable snapshots for the documentation catalogs.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// Wires whose adapter outcome depends on the effective class at the raise site.
pub const CLASS_OVERRIDDEN: &[&str] = &[
    "ERR_INCLUDE_NOT_FOUND",
    "ERR_INCLUDE_PERMISSION_DENIED",
    "ERR_INCLUDE_IS_A_DIRECTORY",
    "ERR_INCLUDE_FILESYSTEM_LOOP",
    "ERR_CONFIG_READ",
    "ERR_VAL_OBJECT_SHAPE",
    "ERR_RENDER_JSON_MALFORMED",
    "ERR_RENDER_JSON_DEPTH_LIMIT",
    "ERR_VAL_UNBOUND_VARIABLE",
    // commands/bead.rs uses exit 3 for a direct invalid formula ID.
    "BEADS_GRAPH_ID_INVALID",
];

/// Serialize the declared rows without changing their declaration order.
#[must_use]
pub fn catalog_value(catalog: &sc_error::Catalog) -> Value {
    json!({
        "schema": "sc-error/catalog/1",
        "crate": catalog.crate_name,
        "version": catalog.version,
        "classes": catalog.classes.iter().zip(catalog.class_descriptions).map(|(class, text)| {
            let mut value = json!({"name": class.name()});
            if !text.is_empty() { value["description"] = json!(text); }
            value
        }).collect::<Vec<_>>(),
        "errors": catalog.errors.iter().map(|entry| {
            let code = entry.code;
            json!({
                "code": code.wire(), "crate": catalog.crate_name, "module": entry.module,
                "class": code.class().name(), "severity": code.severity().as_str(),
                "message": code.message(), "hint": code.hint(), "description": entry.description,
                "placeholders": entry.placeholders.iter().map(|doc| {
                    let mut value = json!({"name": doc.name});
                    if !doc.kind.is_empty() { value["type"] = json!(doc.kind); }
                    if !doc.description.is_empty() { value["description"] = json!(doc.description); }
                    value
                }).collect::<Vec<_>>(),
                "shares_wire": code.shares_wire(),
            })
        }).collect::<Vec<_>>(),
    })
}

/// Serialize one adapter field per wire and sort the omitted wires.
#[must_use]
pub fn overlay_value(
    adapter: &str,
    field: &str,
    entries: &[(&str, Value)],
    omitted: &[&str],
) -> Value {
    let codes: serde_json::Map<_, _> = entries
        .iter()
        .map(|(wire, value)| ((*wire).to_owned(), json!({field: value})))
        .collect();
    let mut overlay = json!({"schema": "sc-error/overlay/1", "adapter": adapter, "codes": codes});
    if !omitted.is_empty() {
        let mut omitted = omitted.to_vec();
        omitted.sort_unstable();
        overlay["omitted"] = json!(omitted);
    }
    overlay
}

/// Locate committed documentation data from a crate manifest directory.
#[must_use]
pub fn errors_path(manifest_dir: &str, file: &str) -> PathBuf {
    Path::new(manifest_dir).join("../../docs/errors").join(file)
}

/// Compare a snapshot; the opt-in switch can create an absent file only.
///
/// # Panics
/// Panics if a snapshot differs, cannot be read, or cannot be created with the
/// explicit first-creation switch. An existing snapshot is never overwritten.
pub fn assert_snapshot(path: &Path, actual: &Value) {
    let rendered = format!("{}\n", serde_json::to_string_pretty(actual).unwrap());
    match std::fs::read_to_string(path) {
        Ok(expected) => assert_eq!(
            expected,
            rendered,
            "{} is stale: the catalog changed; review the diff, delete the file and recreate it in a reviewed commit",
            path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            assert_eq!(
                std::env::var("SC_ERROR_CATALOG_UPDATE").as_deref(),
                Ok("1"),
                "{} is absent; set SC_ERROR_CATALOG_UPDATE=1 for first creation",
                path.display()
            );
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .unwrap()
                .write_all(rendered.as_bytes())
                .unwrap();
        }
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    }
}
