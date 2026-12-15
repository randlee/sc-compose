use std::path::PathBuf;

use crate::reporting::index::ReportIndexError;

#[derive(Debug, thiserror::Error)]
pub enum PublishManifestError {
    #[error(transparent)]
    Index(Box<ReportIndexError>),
    #[error("failed to format publish-manifest timestamp")]
    TimeFormat(#[source] time::error::Format),
    #[error("invalid publish-manifest artifact path for {report_id} {}", path.display())]
    Artifact {
        report_id: String,
        path: PathBuf,
        source: crate::reporting::output::OutputError,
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
