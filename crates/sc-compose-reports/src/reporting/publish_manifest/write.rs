use std::path::{Path, PathBuf};

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::reporting::index::{ReportIndexEntry, build_report_index};

use super::archive::latest_archive_root;
use super::error::{PublishManifestError, missing_required_evidence_error};
use super::files::build_manifest_files;
use super::model::PublishManifestReport;
use super::model::{PUBLISH_MANIFEST_RELATIVE_PATH, PublishManifest, PublishManifestResult};

pub fn write_publish_manifest(root: &Path) -> Result<PublishManifestResult, PublishManifestError> {
    let index = build_report_index(root)
        .map_err(Box::new)
        .map_err(PublishManifestError::Index)?;

    let mut reports = Vec::new();
    for entry in index.entries {
        if should_skip_entry(&entry) {
            continue;
        }

        reports.push(build_manifest_report(root, entry)?);
    }

    let manifest = PublishManifest {
        generated_at: OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .map_err(PublishManifestError::TimeFormat)?,
        reports,
    };
    let manifest_path = PathBuf::from(PUBLISH_MANIFEST_RELATIVE_PATH);
    let manifest_absolute = root.join(&manifest_path);
    if let Some(parent) = manifest_absolute.parent() {
        std::fs::create_dir_all(parent).map_err(|source| PublishManifestError::CreateDir {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(PublishManifestError::Serialize)?;
    std::fs::write(&manifest_absolute, bytes).map_err(|source| PublishManifestError::Write {
        path: manifest_absolute.clone(),
        source,
    })?;

    Ok(PublishManifestResult {
        manifest_path,
        report_count: manifest.reports.len(),
        manifest,
    })
}

pub(super) fn should_skip_entry(entry: &ReportIndexEntry) -> bool {
    !entry.required && !entry.missing_paths.is_empty()
}

pub(super) fn build_manifest_report(
    root: &Path,
    entry: ReportIndexEntry,
) -> Result<PublishManifestReport, PublishManifestError> {
    if !entry.missing_paths.is_empty() {
        return Err(missing_required_evidence_error(&entry));
    }

    let files = build_manifest_files(&entry)?;
    let archive_root = latest_archive_root(root, &entry.report_id)?;

    Ok(PublishManifestReport {
        archive_root,
        report_id: entry.report_id,
        kind: entry.kind,
        entrypoint: entry.entrypoint,
        files,
    })
}
