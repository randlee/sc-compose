use std::fmt;
use std::path::PathBuf;

use crate::reporting::index::ReportIndexError;

#[derive(Debug)]
pub enum PublishManifestError {
    Index(Box<ReportIndexError>),
    TimeFormat(time::error::Format),
    Artifact {
        report_id: String,
        path: PathBuf,
        source: Box<crate::reporting::output::OutputError>,
    },
    ReadArchiveRoot {
        path: PathBuf,
        source: std::io::Error,
    },
    Serialize(serde_json::Error),
    Write(crate::path_utils::WriteError),
}

impl fmt::Display for PublishManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Index(source) => source.fmt(f),
            Self::TimeFormat(_) => f.write_str("failed to format publish-manifest timestamp"),
            Self::Artifact {
                report_id, path, ..
            } => write!(
                f,
                "invalid publish-manifest artifact path for {report_id} {}",
                path.display()
            ),
            Self::ReadArchiveRoot { path, .. } => {
                write!(f, "failed to inspect archive root {}", path.display())
            }
            Self::Serialize(_) => f.write_str("failed to serialize publish manifest"),
            Self::Write(source) => source.fmt(f),
        }
    }
}

impl std::error::Error for PublishManifestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Index(source) => source.source(),
            Self::TimeFormat(source) => Some(source),
            Self::Artifact { source, .. } => Some(source.as_ref()),
            Self::ReadArchiveRoot { source, .. } => Some(source),
            Self::Serialize(source) => Some(source),
            Self::Write(source) => source.source(),
        }
    }
}

impl From<crate::path_utils::WriteError> for PublishManifestError {
    fn from(source: crate::path_utils::WriteError) -> Self {
        Self::Write(source)
    }
}

impl PublishManifestError {
    pub(crate) fn into_write(self) -> Result<(String, std::io::Error), Self> {
        let text = self.to_string();
        match self {
            Self::Write(error) => Ok((text, error.source)),
            other => Err(other),
        }
    }
}
