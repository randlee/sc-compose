use std::path::{Path, PathBuf};

use crate::reporting::index::ReportIndexEntry;
use crate::reporting::output::{latest_report_root, validate_artifact};

use super::error::PublishManifestError;
use super::model::PublishManifestFile;

pub(super) fn build_manifest_files(
    entry: &ReportIndexEntry,
) -> Result<Vec<PublishManifestFile>, PublishManifestError> {
    let latest_report_root = latest_report_root(&entry.report_id);
    let publish_root = PathBuf::from("reports").join(&entry.report_id);

    entry
        .artifacts
        .iter()
        .map(|artifact| {
            Ok(PublishManifestFile {
                role: artifact_role(&entry.entrypoint, &entry.metadata, artifact),
                path: artifact.clone(),
                publish_to: artifact_publish_path(
                    &entry.report_id,
                    artifact,
                    &latest_report_root,
                    &publish_root,
                )?,
            })
        })
        .collect()
}

pub(super) fn artifact_publish_path(
    report_id: &str,
    artifact: &Path,
    latest_report_root: &Path,
    publish_root: &Path,
) -> Result<PathBuf, PublishManifestError> {
    let relative = validate_artifact(artifact, latest_report_root).map_err(|source| {
        PublishManifestError::Artifact {
            report_id: report_id.to_owned(),
            path: artifact.to_path_buf(),
            source: Box::new(source),
        }
    })?;
    Ok(publish_root.join(relative))
}

fn artifact_role(entrypoint: &Path, metadata: &Path, artifact: &Path) -> String {
    if artifact == entrypoint {
        return "entrypoint".to_owned();
    }
    if artifact == metadata {
        return "metadata".to_owned();
    }
    "artifact".to_owned()
}
