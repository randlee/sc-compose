use crate::messages::ARTIFACT_MUST_REMAIN;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::reporting::index::ReportIndexError;

#[derive(Debug, thiserror::Error)]
pub enum PublishManifestError {
    #[error(transparent)]
    Index(Box<ReportIndexError>),
    #[error("failed to format publish-manifest timestamp")]
    TimeFormat(#[source] time::error::Format),
    #[error("invalid publish-manifest artifact path for {report_id} {}: {message}", path.display())]
    InvalidArtifactPath {
        report_id: String,
        path: PathBuf,
        message: String,
    },
    #[error("failed to inspect archive root {}", path.display())]
    ReadArchiveRoot {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to serialize publish manifest")]
    Serialize(#[source] serde_json::Error),
    #[error(transparent)]
    Write(#[from] crate::path_utils::WriteError),
}

impl PublishManifestError {
    pub(crate) fn is_write(&self) -> bool {
        matches!(self, Self::Write(_))
    }
}

pub(super) fn invalid_artifact_path(
    report_id: &str,
    path: &Path,
    latest_report_root: &Path,
    message: impl fmt::Display,
) -> PublishManifestError {
    PublishManifestError::InvalidArtifactPath {
        report_id: report_id.to_owned(),
        path: path.to_path_buf(),
        message: sc_composer::fill(
            ARTIFACT_MUST_REMAIN,
            &[&latest_report_root.display(), &message],
        ),
    }
}
