#![cfg(unix)]

#[cfg(target_os = "linux")]
use std::ffi::OsString;
use std::fs;
#[cfg(target_os = "linux")]
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;

#[path = "../../test-support/fs_fixture.rs"]
mod fs_fixture;
use fs_fixture::temp_root;

#[cfg(unix)]
#[test]
fn source_file_symlink_imports_target_content() {
    let sandbox = temp_root("source-symlink-import");
    let target = sandbox.join("target.md.j2");
    let link = sandbox.join("link.md.j2");
    fs::write(&target, "template content").unwrap();
    symlink(&target, &link).unwrap();
    let store = TemplateStore::templates(sandbox.join("store"));
    let result = store.add(&link, Some("pack")).unwrap();
    assert_eq!(
        fs::read_to_string(result.destination.join("target.md.j2")).unwrap(),
        "template content"
    );
}

use sc_compose_packs::{TemplateStore, pack_error_kind};

#[test]
fn directory_symlinks_are_refused_and_partial_import_removed() {
    let sandbox = temp_root("directory-symlink-import");
    let root = sandbox.to_path_buf();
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
}

#[test]
fn directory_import_refuses_socket_entries_and_removes_partial_pack() {
    let sandbox = temp_root("pack-test");
    let source = sandbox.join("source");
    fs::create_dir(&source).unwrap();
    let _socket = UnixListener::bind(source.join("socket")).unwrap();
    let store = TemplateStore::templates(sandbox.join("store"));

    let error = store.add(&source, Some("imported")).unwrap_err();

    assert_eq!(
        pack_error_kind(&error),
        Some(sc_compose_packs::PackErrorKind::InvalidName)
    );
    assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
    assert!(!store.source_dir.join("imported").exists());
}

#[test]
fn socket_source_is_refused_and_partial_pack_removed() {
    let sandbox = temp_root("pack-test");
    let source = sandbox.join("socket");
    let _socket = UnixListener::bind(&source).unwrap();
    let store = TemplateStore::templates(sandbox.join("store"));

    let error = store.add(&source, Some("imported")).unwrap_err();

    assert_eq!(
        pack_error_kind(&error),
        Some(sc_compose_packs::PackErrorKind::InvalidName)
    );
    assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
    assert!(!store.source_dir.join("imported").exists());
}

#[test]
fn symlink_to_source_directory_is_refused() {
    let sandbox = temp_root("pack-test");
    let root = sandbox.to_path_buf();
    let source = root.join("source");
    fs::create_dir(&source).unwrap();
    let link = root.join("link");
    symlink(&source, &link).unwrap();
    let store = TemplateStore::templates(root.join("store"));
    store
        .add(&link, Some("imported"))
        .expect_err("source symlink must be refused");
    assert!(!store.source_dir.join("imported").exists());
}

#[test]
#[cfg(target_os = "linux")]
fn non_utf8_source_name_requires_explicit_name() {
    let sandbox = temp_root("pack-test");
    let root = sandbox.to_path_buf();
    let source = root.join(OsString::from_vec(vec![0xff]));
    fs::create_dir(&source).unwrap();
    let store = TemplateStore::templates(root.join("store"));
    let error = store.add(&source, None).expect_err("name must be explicit");
    assert!(error.to_string().contains("explicit name"));
    assert!(!store.source_dir.join("template").exists());
    store.add(&source, Some("named")).unwrap();
}

#[test]
fn manifest_errors_other_than_not_found_are_not_ignored() {
    let sandbox = temp_root("pack-test");
    let root = sandbox.to_path_buf();
    let pack = root.join("pack");
    fs::create_dir(&pack).unwrap();
    symlink("template.json", pack.join("template.json")).unwrap();
    let store = TemplateStore::templates(root.clone());
    store.list().expect_err("manifest loop must be reported");
}

#[test]
fn underlying_error_is_not_duplicated_in_the_error_chain() {
    use std::error::Error;
    let sandbox = temp_root("pack-test");
    let root = sandbox.to_path_buf();
    let source = root.join("missing");
    let store = TemplateStore::templates(root.join("store"));
    let error = store.add(&source, Some("name")).unwrap_err();
    assert_eq!(
        pack_error_kind(&error),
        Some(sc_compose_packs::PackErrorKind::Io)
    );
    let underlying = error.source().expect("underlying IO error").to_string();
    let chain = format!("{error}: {underlying}");
    assert_eq!(chain.matches(&underlying).count(), 1);
}

#[test]
fn destination_inside_source_is_refused_without_partial_pack() {
    let sandbox = temp_root("pack-test");
    let root = sandbox.to_path_buf();
    let source = root.join("source");
    fs::create_dir(&source).unwrap();
    let store = TemplateStore::templates(source.join("store"));
    store
        .add(&source, Some("nested"))
        .expect_err("nested destination must be refused");
    assert!(!store.source_dir.join("nested").exists());
}

#[test]
fn uppercase_template_suffix_is_used_for_suggestions() {
    let sandbox = temp_root("pack-test");
    let root = sandbox.to_path_buf();
    fs::write(root.join("hello.j2"), "query.SQL.J2").unwrap();
    let store = TemplateStore::examples(root.clone());
    assert_eq!(
        sc_compose_packs::suggest(&store, "sql").unwrap().as_deref(),
        Some("hello")
    );
}
