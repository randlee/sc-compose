use crate::messages::REPORT_ID_DOES;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::reporting::catalog::{CatalogError, load_report_catalog};
use crate::reporting::output::{ReportMetadata, latest_report_root, validate_artifact};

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

impl ReportIndexEntry {
    pub(crate) fn require_evidence(&self) -> Result<(), ReportIndexError> {
        if self.missing_paths.is_empty() {
            Ok(())
        } else {
            Err(ReportIndexError::MissingRequiredEvidence {
                report_id: self.report_id.clone(),
                missing_paths: self.missing_paths.clone(),
            })
        }
    }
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
    #[error(transparent)]
    Catalog(Box<CatalogError>),
    #[error("failed to read report metadata {}", path.display())]
    ReadMetadata {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to parse report metadata {}", path.display())]
    ParseMetadata {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("invalid report output {}", path.display())]
    Output {
        path: PathBuf,
        #[source]
        source: super::output::OutputError,
    },
    #[error("invalid report metadata {}: {message}", path.display())]
    InvalidMetadata { path: PathBuf, message: String },
    #[error("failed to inspect report evidence {}", path.display())]
    InspectPath {
        path: PathBuf,
        source: std::io::Error,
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
    let catalog = load_report_catalog(root)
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
        entry.require_evidence()?;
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
    if !evidence_exists(root, &report.entrypoint)? {
        missing_paths.push(report.entrypoint.clone());
    }
    if !evidence_exists(root, &report.metadata)? {
        missing_paths.push(report.metadata.clone());
    }

    let mut status = None;
    let mut produced_at = None;
    let mut artifacts = Vec::new();
    if missing_paths.is_empty() {
        let metadata = read_metadata(root, &report.metadata)?;
        if metadata.report_id != report.id {
            return Err(ReportIndexError::InvalidMetadata {
                path: root.join(&report.metadata),
                message: sc_composer::fill(REPORT_ID_DOES, &[&metadata.report_id, &report.id]),
            });
        }
        let report_root = latest_report_root(&report.id);
        for artifact in &metadata.artifacts {
            validate_artifact(Path::new(artifact), &report_root).map_err(|source| {
                ReportIndexError::Output {
                    path: root.join(&report.metadata),
                    source,
                }
            })?;
        }
        status = Some(metadata.status);
        produced_at = Some(metadata.produced_at);
        artifacts = metadata.artifacts.into_iter().map(PathBuf::from).collect();
        for artifact in &artifacts {
            if !evidence_exists(root, artifact)? {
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

fn evidence_exists(root: &Path, relative: &Path) -> Result<bool, ReportIndexError> {
    let path = root.join(relative);
    path.try_exists()
        .map_err(|source| ReportIndexError::InspectPath { path, source })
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

#[cfg(test)]
mod typed_source_tests {
    use crate::fs_fixture::{temp_root, write_file};
    use std::error::Error;
    use std::path::PathBuf;

    #[test]
    fn index_output_error_keeps_typed_source_and_metadata_path_once() {
        let root = temp_root("index-output-context");
        let entrypoint = PathBuf::from("reports/latest/demo/index.html");
        let metadata = PathBuf::from("reports/latest/demo/report.json");
        write_file(&root.join(&entrypoint), "report");
        write_file(&root.join(&metadata), &serde_json::json!({
            "report_id": "demo", "kind": "test", "produced_at": "controlled", "status": "pass",
            "entrypoint": "reports/latest/demo/index.html", "artifacts": ["reports/latest/other/out.html"]
        }).to_string());
        let error = super::index_entry(
            &root,
            crate::reporting::catalog::ReportDefinition {
                id: "demo".to_owned(),
                kind: "test".to_owned(),
                producer: "test".to_owned(),
                required: true,
                entrypoint,
                metadata: metadata.clone(),
            },
        )
        .unwrap_err();
        let expected_path = root.join(&metadata);
        assert!(
            matches!(&error, super::ReportIndexError::Output { path, .. } if path == &expected_path)
        );
        let source = error.source().expect("typed output source");
        assert!(source.is::<crate::reporting::output::OutputError>());
        assert_eq!(
            format!("{error}\n{source}")
                .matches(expected_path.display().to_string().as_str())
                .count(),
            1
        );
    }
}
