use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::reporting::catalog::{CatalogError, ReportCatalog};
use crate::reporting::output::ReportMetadata;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportIndexEntry {
    pub report_id: String,
    pub kind: String,
    pub required: bool,
    pub status: Option<String>,
    pub produced_at: Option<String>,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub entrypoint: PathBuf,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub metadata: PathBuf,
    #[serde(serialize_with = "crate::path_utils::serialize_paths")]
    pub artifacts: Vec<PathBuf>,
    #[serde(serialize_with = "crate::path_utils::serialize_paths")]
    pub missing_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportIndex {
    pub entries: Vec<ReportIndexEntry>,
}

impl Serialize for ReportIndex {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut result = serializer.serialize_struct("ReportIndex", 2)?;
        result.serialize_field("report_count", &self.entries.len())?;
        result.serialize_field("entries", &self.entries)?;
        result.end()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportVerifyResult {
    pub required_count: usize,
    pub verified_count: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum ReportIndexError {
    #[error("{0}")]
    Catalog(Box<CatalogError>),
    #[error("failed to read report metadata {}: {source}", path.display())]
    ReadMetadata {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to parse report metadata {}: {source}", path.display())]
    ParseMetadata {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error(
        "missing required report evidence for {report_id}: {}",
        display_paths(missing_paths)
    )]
    MissingRequiredEvidence {
        report_id: String,
        missing_paths: Vec<PathBuf>,
    },
}
fn display_paths(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn build_report_index(root: &Path) -> Result<ReportIndex, ReportIndexError> {
    let catalog = ReportCatalog::load(root)
        .map_err(Box::new)
        .map_err(ReportIndexError::Catalog)?;
    let mut entries = Vec::with_capacity(catalog.reports.len());
    for report in catalog.reports {
        entries.push(index_entry(root, report)?);
    }
    Ok(ReportIndex { entries })
}

pub fn verify_required_reports(root: &Path) -> Result<ReportVerifyResult, ReportIndexError> {
    let index = build_report_index(root)?;
    let required_entries: Vec<_> = index
        .entries
        .iter()
        .filter(|entry| entry.required)
        .collect();
    for entry in &required_entries {
        if !entry.missing_paths.is_empty() {
            return Err(ReportIndexError::MissingRequiredEvidence {
                report_id: entry.report_id.clone(),
                missing_paths: entry.missing_paths.clone(),
            });
        }
    }
    let required_count = required_entries.len();
    Ok(ReportVerifyResult {
        required_count,
        verified_count: required_count,
    })
}

fn index_entry(
    root: &Path,
    report: crate::reporting::catalog::ReportDefinition,
) -> Result<ReportIndexEntry, ReportIndexError> {
    let mut missing_paths = Vec::new();
    if !root.join(&report.entrypoint).exists() {
        missing_paths.push(report.entrypoint.clone());
    }
    if !root.join(&report.metadata).exists() {
        missing_paths.push(report.metadata.clone());
    }

    let mut status = None;
    let mut produced_at = None;
    let mut artifacts = Vec::new();
    if missing_paths.is_empty() {
        let metadata = read_metadata(root, &report.metadata)?;
        status = Some(metadata.status);
        produced_at = Some(metadata.produced_at);
        artifacts = metadata.artifacts.into_iter().map(PathBuf::from).collect();
        for artifact in &artifacts {
            if !root.join(artifact).exists() {
                missing_paths.push(artifact.clone());
            }
        }
    }

    Ok(ReportIndexEntry {
        report_id: report.id,
        kind: report.kind,
        required: report.required,
        status,
        produced_at,
        entrypoint: report.entrypoint,
        metadata: report.metadata,
        artifacts,
        missing_paths,
    })
}

fn read_metadata(root: &Path, relative_path: &Path) -> Result<ReportMetadata, ReportIndexError> {
    let path = root.join(relative_path);
    let bytes = std::fs::read(&path).map_err(|source| ReportIndexError::ReadMetadata {
        path: path.clone(),
        source,
    })?;
    serde_json::from_slice(&bytes)
        .map_err(|source| ReportIndexError::ParseMetadata { path, source })
}
