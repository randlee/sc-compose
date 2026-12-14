use std::fmt;
use std::path::{Path, PathBuf};

use crate::reporting::index::{ReportIndexEntry, ReportIndexError};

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
    #[error("failed to create publish-manifest dir {}", path.display())]
    CreateDir {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to serialize publish manifest")]
    Serialize(#[source] serde_json::Error),
    #[error("failed to write publish manifest {}", path.display())]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl PublishManifestError {
    pub(crate) fn is_write(&self) -> bool {
        matches!(self, Self::CreateDir { .. } | Self::Write { .. })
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
        message: format!(
            "artifact must remain under {}: {message}",
            latest_report_root.display()
        ),
    }
}

pub(super) fn missing_required_evidence_error(entry: &ReportIndexEntry) -> PublishManifestError {
    PublishManifestError::Index(Box::new(ReportIndexError::MissingRequiredEvidence {
        report_id: entry.report_id.clone(),
        missing_paths: entry.missing_paths.clone(),
    }))
}
