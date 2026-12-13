use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::path_utils::validate_relative_path;

pub(crate) const REPORT_CATALOG_RELATIVE_PATH: &str = "reports/catalog/reports.toml";

const ALLOWED_REPORT_KINDS: &[&str] = &[
    "lint",
    "test",
    "smoke",
    "diagram",
    "state_machine",
    "sql_query",
    "custom",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ReportCatalog {
    #[serde(
        serialize_with = "crate::path_utils::serialize_path",
        skip_deserializing
    )]
    pub(crate) catalog_path: PathBuf,
    #[serde(rename(deserialize = "report"))]
    pub(crate) reports: Vec<ReportDefinition>,
}

impl ReportCatalog {
    pub(crate) fn load(repo_root: &Path) -> Result<Self, CatalogError> {
        let catalog_path = repo_root.join(REPORT_CATALOG_RELATIVE_PATH);
        let contents =
            std::fs::read_to_string(&catalog_path).map_err(|source| CatalogError::Read {
                path: catalog_path.clone(),
                source,
            })?;
        let mut catalog: Self =
            toml::from_str(&contents).map_err(|source| CatalogError::Parse {
                path: catalog_path.clone(),
                source: Box::new(source),
            })?;
        catalog.catalog_path = catalog_path;
        let mut seen_ids = BTreeSet::new();
        for report in &catalog.reports {
            if !ALLOWED_REPORT_KINDS.contains(&report.kind.as_str()) {
                return Err(CatalogError::Invalid(format!(
                    "report '{}' uses unsupported kind '{}'",
                    report.id, report.kind
                )));
            }
            for (field, path) in [
                ("entrypoint", &report.entrypoint),
                ("metadata", &report.metadata),
            ] {
                validate_relative_path(path).map_err(|()| {
                    CatalogError::Invalid(format!(
                        "report '{}' field '{field}' must be a normalized relative path",
                        report.id
                    ))
                })?;
            }
            if !seen_ids.insert(&report.id) {
                return Err(CatalogError::Invalid(format!(
                    "duplicate report id '{}' in {}",
                    report.id, REPORT_CATALOG_RELATIVE_PATH
                )));
            }
        }
        Ok(catalog)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ReportDefinition {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) producer: String,
    pub(crate) required: bool,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub(crate) entrypoint: PathBuf,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub(crate) metadata: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum CatalogError {
    #[error("failed to read report catalog {}: {source}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to parse report catalog {}: {source}", path.display())]
    Parse {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },
    #[error("{0}")]
    Invalid(String),
}
