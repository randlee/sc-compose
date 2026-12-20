#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};

use crate::fs_fixture::temp_root;
use crate::reporting::index::ReportIndexEntry;
use crate::reporting::output::ARCHIVE_ROOT_RELATIVE_PATH;

use super::archive::latest_archive_root;
use super::files::{artifact_publish_path, build_manifest_files};
use super::model::{PublishManifest, PublishManifestFile, PublishManifestReport};

fn report_metadata_path(root: &Path, report_id: &str) -> PathBuf {
    root.join(crate::reporting::output::latest_report_root(report_id).join("report.json"))
}

#[test]
fn artifact_publish_error_preserves_typed_output_source() {
    use std::error::Error;
    let latest_report_root = Path::new("reports/latest/smoke");
    let error = artifact_publish_path(
        "smoke",
        Path::new("reports/latest/other/index.html"),
        latest_report_root,
        Path::new("reports/smoke"),
    )
    .unwrap_err();
    assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
    assert_eq!(error.class(), sc_composer::codes::CONFIG);
    assert_eq!(
        error.to_string(),
        "invalid publish-manifest artifact path for smoke reports/latest/other/index.html"
    );
    let source = error.source().expect("typed artifact path source");
    assert!(source.is::<sc_error::Error>());
    assert!(source.to_string().contains("artifact must remain under"));
    assert!(
        source
            .to_string()
            .contains(&latest_report_root.display().to_string())
    );
    assert_eq!(
        format!("{error}\n{source}")
            .matches("artifact must remain under")
            .count(),
        1
    );
}

#[test]
fn artifact_publish_path_rejects_parent_escaped_artifact() {
    let latest_report_root = Path::new("reports/latest").join("smoke");
    let publish_root = Path::new("reports").join("smoke");

    let error = artifact_publish_path(
        "smoke",
        Path::new("reports/latest/../escape.html"),
        &latest_report_root,
        &publish_root,
    )
    .unwrap_err();

    assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
    assert_eq!(error.class(), sc_composer::codes::CONFIG);
    assert_eq!(
        error.to_string(),
        "invalid publish-manifest artifact path for smoke reports/latest/../escape.html"
    );
}

#[test]
fn artifact_publish_path_rejects_empty_remainder_at_report_root() {
    let latest_report_root = Path::new("reports/latest").join("smoke");
    let publish_root = Path::new("reports").join("smoke");

    let error = artifact_publish_path(
        "smoke",
        &latest_report_root,
        &latest_report_root,
        &publish_root,
    )
    .unwrap_err();

    assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
    assert_eq!(error.class(), sc_composer::codes::CONFIG);
    assert_eq!(
        error.to_string(),
        format!(
            "invalid publish-manifest artifact path for smoke {}",
            latest_report_root.display()
        )
    );
}

#[test]
fn artifact_publish_path_rejects_absolute_artifact_at_manifest_surface() {
    let latest_report_root = Path::new("reports/latest").join("smoke");
    let publish_root = Path::new("reports").join("smoke");
    let artifact = std::env::current_dir()
        .expect("current directory")
        .join("reports/latest/smoke/index.html");

    let error =
        artifact_publish_path("smoke", &artifact, &latest_report_root, &publish_root).unwrap_err();

    assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
    assert_eq!(error.class(), sc_composer::codes::CONFIG);
    assert!(
        error
            .to_string()
            .starts_with("invalid publish-manifest artifact path for smoke ")
    );
}

#[test]
fn build_manifest_files_preserves_roles_and_publish_paths() {
    let entry = ReportIndexEntry {
        report_id: "smoke".to_owned(),
        kind: "smoke".to_owned(),
        required: true,
        status: Some("ok".to_owned()),
        produced_at: Some("2026-07-25T00:00:00Z".to_owned()),
        entrypoint: PathBuf::from("reports/latest/smoke/index.html"),
        metadata: PathBuf::from("reports/latest/smoke/metadata.json"),
        artifacts: vec![
            PathBuf::from("reports/latest/smoke/index.html"),
            PathBuf::from("reports/latest/smoke/metadata.json"),
            PathBuf::from("reports/latest/smoke/panels/chart.html"),
        ],
        missing_paths: Vec::new(),
    };

    let files = build_manifest_files(&entry).expect("manifest files");

    assert_eq!(files.len(), 3);
    assert_eq!(files[0].role, "entrypoint");
    assert_eq!(
        files[0].publish_to,
        PathBuf::from("reports/smoke/index.html")
    );
    assert_eq!(files[1].role, "metadata");
    assert_eq!(
        files[1].publish_to,
        PathBuf::from("reports/smoke/metadata.json")
    );
    assert_eq!(files[2].role, "artifact");
    assert_eq!(
        files[2].publish_to,
        PathBuf::from("reports/smoke/panels/chart.html")
    );
}

#[test]
fn manifest_serialization_preserves_forward_slash_paths() {
    let manifest = PublishManifest {
        generated_at: "2026-08-30T00:00:00Z".to_owned(),
        reports: vec![PublishManifestReport {
            report_id: "smoke".to_owned(),
            kind: "smoke".to_owned(),
            entrypoint: PathBuf::from(r"reports\latest\smoke\index.html"),
            archive_root: Some(PathBuf::from(r"reports\archive\2026-08-30\smoke")),
            files: vec![PublishManifestFile {
                role: "entrypoint".to_owned(),
                path: PathBuf::from(r"reports\latest\smoke\index.html"),
                publish_to: PathBuf::from(r"reports\smoke\index.html"),
            }],
        }],
    };

    let value = serde_json::to_value(manifest).expect("serialize manifest");

    assert_eq!(
        value["reports"][0]["entrypoint"],
        "reports/latest/smoke/index.html"
    );
    assert_eq!(
        value["reports"][0]["archive_root"],
        "reports/archive/2026-08-30/smoke"
    );
    assert_eq!(
        value["reports"][0]["files"][0]["path"],
        "reports/latest/smoke/index.html"
    );
    assert_eq!(
        value["reports"][0]["files"][0]["publish_to"],
        "reports/smoke/index.html"
    );
}

#[test]
fn latest_archive_root_selects_lexically_latest_archive_directory() {
    let root = temp_root("publish-manifest-latest-archive-root");
    create_dir(
        &root
            .join(ARCHIVE_ROOT_RELATIVE_PATH)
            .join("2026-07-14T01-00-00Z")
            .join("sc-lint"),
    );
    create_dir(
        &root
            .join(ARCHIVE_ROOT_RELATIVE_PATH)
            .join("2026-07-15T09-00-00Z")
            .join("sc-lint"),
    );

    let archive_root = latest_archive_root(&root, "sc-lint")
        .unwrap()
        .expect("archive root");

    assert_eq!(
        archive_root,
        PathBuf::from(ARCHIVE_ROOT_RELATIVE_PATH)
            .join("2026-07-15T09-00-00Z")
            .join("sc-lint")
    );
}

fn create_dir(path: &Path) {
    fs::create_dir_all(path).expect("create dir");
}

#[test]
fn publish_manifest_error_messages_and_sources_stay_compatible() {
    use std::error::Error;

    const SMOKE_METADATA_PATH: &str = "reports/latest/smoke/report.json";

    fn check<E: Error + 'static>(error: &sc_error::Error, message: &str, code: sc_error::Code) {
        assert_eq!(error.to_string(), message);
        assert_eq!(error.code(), Some(code));
        assert_eq!(
            error.class(),
            if code == sc_composer::codes::ERR_RENDER_WRITE {
                sc_composer::codes::RENDER
            } else {
                sc_composer::codes::CONFIG
            }
        );
        assert!(error.source().expect("original cause").is::<E>());
    }

    check::<std::io::Error>(
        &crate::error::config(
            sc_error::fill(
                crate::messages::MANIFEST_ARCHIVE_ROOT,
                &[&Path::new("archive").display()],
            ),
            std::io::Error::other("read denied"),
        ),
        "failed to inspect archive root archive",
        sc_composer::codes::ERR_CONFIG_PARSE,
    );
    check::<serde_json::Error>(
        &crate::error::config(
            crate::messages::MANIFEST_SERIALIZE.to_owned(),
            serde_json::from_str::<serde_json::Value>("{").unwrap_err(),
        ),
        "failed to serialize publish manifest",
        sc_composer::codes::ERR_CONFIG_PARSE,
    );
    check::<time::error::Format>(
        &crate::error::config(
            crate::messages::MANIFEST_TIME_FORMAT.to_owned(),
            time::Date::MIN
                .format(&time::macros::format_description!("[hour]"))
                .unwrap_err(),
        ),
        "failed to format publish-manifest timestamp",
        sc_composer::codes::ERR_CONFIG_PARSE,
    );
    check::<std::io::Error>(
        &crate::error::write(
            Path::new("manifest.json"),
            std::io::Error::other("write denied"),
        ),
        "failed to write manifest.json",
        sc_composer::codes::ERR_RENDER_WRITE,
    );

    let root = temp_root("publish-manifest-index-read");
    fs::create_dir_all(root.join("reports/catalog")).unwrap();
    fs::write(
        root.join(crate::reporting::catalog::REPORT_CATALOG_RELATIVE_PATH),
        format!("[[report]]\nid='smoke'\nkind='custom'\nproducer='test'\nrequired=true\nentrypoint='reports/latest/smoke/index.html'\nmetadata='{SMOKE_METADATA_PATH}'\n"),
    )
    .unwrap();
    fs::create_dir_all(root.join("reports/latest/smoke")).unwrap();
    fs::write(root.join("reports/latest/smoke/index.html"), "entrypoint").unwrap();
    fs::create_dir(root.join("reports/latest/smoke/report.json")).unwrap();
    let index_error = crate::reporting::index::build_report_index(&root).unwrap_err();
    check::<std::io::Error>(
        &index_error,
        &format!(
            "failed to read report metadata {}",
            root.join(SMOKE_METADATA_PATH).display()
        ),
        sc_composer::codes::ERR_CONFIG_PARSE,
    );

    let invalid_root = temp_root("publish-manifest-index-invalid-metadata");
    fs::create_dir_all(invalid_root.join("reports/catalog")).unwrap();
    fs::write(
        invalid_root.join(crate::reporting::catalog::REPORT_CATALOG_RELATIVE_PATH),
        format!("[[report]]\nid='smoke'\nkind='custom'\nproducer='test'\nrequired=true\nentrypoint='reports/latest/smoke/index.html'\nmetadata='{SMOKE_METADATA_PATH}'\n"),
    )
    .unwrap();
    fs::create_dir_all(invalid_root.join("reports/latest/smoke")).unwrap();
    fs::write(
        invalid_root.join("reports/latest/smoke/index.html"),
        "entrypoint",
    )
    .unwrap();
    fs::write(
        invalid_root.join("reports/latest/smoke/report.json"),
        r#"{"report_id":"other","kind":"custom","produced_at":"controlled","status":"pass","entrypoint":"reports/latest/smoke/index.html","artifacts":[]}"#,
    )
    .unwrap();
    let no_cause = crate::reporting::index::build_report_index(&invalid_root).unwrap_err();
    let expected_path = report_metadata_path(&invalid_root, "smoke");
    assert_eq!(
        no_cause.to_string(),
        format!(
            "invalid report metadata {}: report id 'other' does not match catalog id 'smoke'",
            expected_path.display()
        )
    );
    assert!(no_cause.source().is_none());
}
