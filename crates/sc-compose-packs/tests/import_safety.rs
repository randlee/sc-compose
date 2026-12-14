#![cfg(unix)]

#[cfg(target_os = "linux")]
use std::ffi::OsString;
use std::fs;
#[cfg(target_os = "linux")]
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use sc_compose_packs::TemplateStore;

static NEXT: AtomicU64 = AtomicU64::new(0);

fn sandbox() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pack-import-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn directory_symlinks_are_refused_and_partial_import_removed() {
    let root = sandbox();
    let source = root.join("source");
    let outside = root.join("outside");
    fs::create_dir(&source).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("data.j2"), "data").unwrap();
    symlink(&outside, source.join("link")).unwrap();
    let store = TemplateStore::templates(root.join("store"));
    store
        .add(&source, Some("imported"))
        .expect_err("directory symlink must be refused");
    assert!(!store.source_dir.join("imported").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn symlink_to_source_directory_is_refused() {
    let root = sandbox();
    let source = root.join("source");
    fs::create_dir(&source).unwrap();
    let link = root.join("link");
    symlink(&source, &link).unwrap();
    let store = TemplateStore::templates(root.join("store"));
    store
        .add(&link, Some("imported"))
        .expect_err("source symlink must be refused");
    assert!(!store.source_dir.join("imported").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[cfg(target_os = "linux")]
fn non_utf8_source_name_requires_explicit_name() {
    let root = sandbox();
    let source = root.join(OsString::from_vec(vec![0xff]));
    fs::create_dir(&source).unwrap();
    let store = TemplateStore::templates(root.join("store"));
    let error = store.add(&source, None).expect_err("name must be explicit");
    assert!(error.to_string().contains("explicit name"));
    assert!(!store.source_dir.join("template").exists());
    store.add(&source, Some("named")).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn manifest_errors_other_than_not_found_are_not_ignored() {
    let root = sandbox();
    let pack = root.join("pack");
    fs::create_dir(&pack).unwrap();
    symlink("template.json", pack.join("template.json")).unwrap();
    let store = TemplateStore::templates(root.clone());
    store.list().expect_err("manifest loop must be reported");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn underlying_error_is_not_duplicated_in_the_error_chain() {
    use std::error::Error;
    let root = sandbox();
    let source = root.join("missing");
    let store = TemplateStore::templates(root.join("store"));
    let sc_compose_packs::AddError::Other(error) = store.add(&source, Some("name")).unwrap_err()
    else {
        panic!("expected a source error");
    };
    let underlying = error.source().expect("underlying IO error").to_string();
    let chain = format!("{error}: {underlying}");
    assert_eq!(chain.matches(&underlying).count(), 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn destination_inside_source_is_refused_without_partial_pack() {
    let root = sandbox();
    let source = root.join("source");
    fs::create_dir(&source).unwrap();
    let store = TemplateStore::templates(source.join("store"));
    store
        .add(&source, Some("nested"))
        .expect_err("nested destination must be refused");
    assert!(!store.source_dir.join("nested").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn uppercase_template_suffix_is_used_for_suggestions() {
    let root = sandbox();
    fs::write(root.join("hello.j2"), "query.SQL.J2").unwrap();
    let store = TemplateStore::examples(root.clone());
    let examples = sc_compose_packs::load_examples(&store).unwrap();
    assert_eq!(
        sc_compose_packs::nearest_example("sql", &examples),
        Some("hello")
    );
    fs::remove_dir_all(root).unwrap();
}
