use crate::messages::{ARTIFACT_MUST_REMAIN_2, ENTRYPOINT_MUST_REMAIN};
use std::path::{Path, PathBuf};

use super::OutputError;
use crate::path_utils::{is_normalized_relative_path, normalize_relative_path};

pub const LATEST_ROOT_RELATIVE_PATH: &str = "reports/latest";
pub const ARCHIVE_ROOT_RELATIVE_PATH: &str = "reports/archive";

pub(super) fn validated_report_root(
    entrypoint: &Path,
    report_id: &str,
) -> Result<PathBuf, OutputError> {
    validate_report_id(report_id)?;
    let report_root = latest_report_root(report_id);
    if !is_normalized_relative_path(entrypoint) || !entrypoint.starts_with(&report_root) {
        return Err(OutputError::InvalidPath {
            path: entrypoint.to_path_buf(),
            message: sc_composer::fill(ENTRYPOINT_MUST_REMAIN, &[&report_root.display()]),
        });
    }
    Ok(report_root)
}

pub(crate) fn latest_report_root(report_id: &str) -> PathBuf {
    PathBuf::from(LATEST_ROOT_RELATIVE_PATH).join(report_id)
}

pub(in crate::reporting) fn validate_report_id(report_id: &str) -> Result<(), OutputError> {
    let path = Path::new(report_id);
    if !is_normalized_relative_path(path)
        || path.components().count() != 1
        || report_id.contains(['/', '\\'])
    {
        return Err(OutputError::InvalidPath {
            path: path.to_path_buf(),
            message: "report id must be one normal path component".to_owned(),
        });
    }
    Ok(())
}

pub(super) fn archive_root(archive_label: &str, report_id: &str) -> PathBuf {
    PathBuf::from(ARCHIVE_ROOT_RELATIVE_PATH)
        .join(archive_label)
        .join(report_id)
}

pub(in crate::reporting) fn validate_artifact(
    artifact: &Path,
    latest_report_root: &Path,
) -> Result<PathBuf, OutputError> {
    if !is_normalized_relative_path(artifact)
        || artifact
            .components()
            .any(|component| component.as_os_str().to_string_lossy().contains('\\'))
    {
        return Err(OutputError::InvalidPath {
            path: artifact.to_path_buf(),
            message: "artifact must be a normalized relative path".to_owned(),
        });
    }
    let relative = artifact
        .strip_prefix(latest_report_root)
        .map_err(|_strip_error| OutputError::InvalidPath {
            path: artifact.to_path_buf(),
            message: sc_composer::fill(ARTIFACT_MUST_REMAIN_2, &[&latest_report_root.display()]),
        })?;
    normalize_relative_path(relative).map_err(|message| OutputError::InvalidPath {
        path: artifact.to_path_buf(),
        message,
    })
}
