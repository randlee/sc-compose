use std::path::{Path, PathBuf};

use crate::reporting::index::ReportIndexEntry;
use crate::reporting::output::{latest_report_root, validate_artifact};

use super::model::PublishManifestFile;
use crate::messages::MANIFEST_ARTIFACT;

pub(super) fn build_manifest_files(
    entry: &ReportIndexEntry,
) -> Result<Vec<PublishManifestFile>, crate::ReportsError> {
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
) -> Result<PathBuf, crate::ReportsError> {
    let relative = validate_artifact(artifact, latest_report_root).map_err(|source| {
        crate::error::classify(
            source,
            &sc_error::fill(MANIFEST_ARTIFACT, &[&report_id, &artifact.display()]),
        )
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
