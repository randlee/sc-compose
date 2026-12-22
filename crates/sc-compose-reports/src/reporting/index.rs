use crate::messages::{INDEX_INVALID_METADATA, INDEX_OUTPUT, INDEX_PARSE_METADATA, REPORT_ID_DOES};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::reporting::catalog::load_report_catalog;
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
    pub(crate) fn require_evidence(&self) -> Result<(), crate::ReportsError> {
        if self.missing_paths.is_empty() {
            Ok(())
        } else {
            let paths = self
                .missing_paths
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            Err(
                sc_error::Error::io(&self.missing_paths[0], std::io::ErrorKind::NotFound.into())
                    .with_message(sc_error::fill(
                        crate::messages::INDEX_MISSING_EVIDENCE,
                        &[&self.report_id, &paths],
                    ))
                    .with_field("report_id", self.report_id.clone()),
            )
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

pub fn build_report_index(root: &Path) -> Result<ReportIndex, crate::ReportsError> {
    let catalog = load_report_catalog(root)?;
    let mut entries = Vec::with_capacity(catalog.reports.len());
    for report in catalog.reports {
        entries.push(index_entry(root, report)?);
    }
    Ok(ReportIndex { entries })
}

pub fn verify_required_reports(root: &Path) -> Result<ReportVerifyResult, crate::ReportsError> {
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
) -> Result<ReportIndexEntry, crate::ReportsError> {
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
            return Err(crate::error::config_parse(
                &root.join(&report.metadata),
                sc_error::fill(
                    INDEX_INVALID_METADATA,
                    &[
                        &root.join(&report.metadata).display(),
                        &sc_error::fill(REPORT_ID_DOES, &[&metadata.report_id, &report.id]),
                    ],
                ),
            ));
        }
        let report_root = latest_report_root(&report.id);
        for artifact in &metadata.artifacts {
            validate_artifact(Path::new(artifact), &report_root).map_err(|source| {
                crate::error::config_parse(
                    &root.join(&report.metadata),
                    sc_error::fill(INDEX_OUTPUT, &[&root.join(&report.metadata).display()]),
                )
                .with_source(source)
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

fn evidence_exists(root: &Path, relative: &Path) -> Result<bool, crate::ReportsError> {
    let path = root.join(relative);
    path.try_exists()
        .map_err(|source| sc_error::Error::io(&path, source))
}

fn read_metadata(root: &Path, relative_path: &Path) -> Result<ReportMetadata, crate::ReportsError> {
    let path = root.join(relative_path);
    let bytes = std::fs::read(&path).map_err(|source| sc_error::Error::io(&path, source))?;
    serde_json::from_slice(&bytes).map_err(crate::error::parse_file(&path, INDEX_PARSE_METADATA))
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
        assert_eq!(error.code(), sc_composer::codes::ERR_CONFIG_PARSE);
        assert_eq!(error.class(), sc_composer::codes::CONFIG);
        assert_eq!(
            error.to_string(),
            format!("invalid report output {}", expected_path.display())
        );
        let source = error.source().expect("typed output source");
        assert!(source.is::<sc_error::Error>());
        assert_eq!(
            format!("{error}\n{source}")
                .matches(expected_path.display().to_string().as_str())
                .count(),
            1
        );
    }
}
