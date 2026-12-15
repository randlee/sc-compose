#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};

use crate::fs_fixture::temp_root;
use crate::reporting::index::ReportIndexEntry;
use crate::reporting::output::ARCHIVE_ROOT_RELATIVE_PATH;

use super::archive::latest_archive_root;
use super::files::{artifact_publish_path, build_manifest_files};
use super::model::{PublishManifest, PublishManifestFile, PublishManifestReport};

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
    let source = error.source().expect("typed artifact path source");
    assert!(source.is::<crate::reporting::output::OutputError>());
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

    assert!(
        matches!(error, super::error::PublishManifestError::Artifact { ref report_id, .. } if report_id == "smoke")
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

    assert!(
        matches!(error, super::error::PublishManifestError::Artifact { ref report_id, .. } if report_id == "smoke")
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

    assert!(
        matches!(error, super::error::PublishManifestError::Artifact { ref report_id, .. } if report_id == "smoke")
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
    use super::error::PublishManifestError;
    use crate::reporting::index::ReportIndexError;
    use std::error::Error;

    fn check<E: Error + 'static>(error: &PublishManifestError, message: &str) {
        assert_eq!(error.to_string(), message);
        assert!(error.source().expect("original cause").is::<E>());
    }

    check::<std::io::Error>(
        &PublishManifestError::ReadArchiveRoot {
            path: PathBuf::from("archive"),
            source: std::io::Error::other("read denied"),
        },
        "failed to inspect archive root archive",
    );
    check::<serde_json::Error>(
        &PublishManifestError::Serialize(
            serde_json::from_str::<serde_json::Value>("{").unwrap_err(),
        ),
        "failed to serialize publish manifest",
    );
    check::<time::error::Format>(
        &PublishManifestError::TimeFormat(
            time::Date::MIN
                .format(&time::macros::format_description!("[hour]"))
                .unwrap_err(),
        ),
        "failed to format publish-manifest timestamp",
    );
    check::<std::io::Error>(
        &crate::path_utils::WriteError {
            path: PathBuf::from("manifest.json"),
            source: std::io::Error::other("write denied"),
        }
        .into(),
        "failed to write manifest.json",
    );
    check::<std::io::Error>(
        &PublishManifestError::Index(Box::new(ReportIndexError::ReadMetadata {
            path: PathBuf::from("metadata.json"),
            source: std::io::Error::other("metadata denied"),
        })),
        "failed to read report metadata metadata.json",
    );
    let no_cause = PublishManifestError::Index(Box::new(ReportIndexError::InvalidMetadata {
        path: PathBuf::from("metadata.json"),
        message: "invalid".into(),
    }));
    assert_eq!(
        no_cause.to_string(),
        "invalid report metadata metadata.json: invalid"
    );
    assert!(no_cause.source().is_none());
}
