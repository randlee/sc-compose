use crate::messages::{
    DUPLICATE_REPORT_ID, MUST_DEFINE_ONE, REPORT_CATALOG_OUTPUT, REPORT_CATALOG_PARSE,
    REPORT_CATALOG_READ, REPORT_FIELD_MUST, REPORT_USES_UNSUPPORTED,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::path_utils::is_normalized_relative_path;

pub const REPORT_CATALOG_RELATIVE_PATH: &str = "reports/catalog/reports.toml";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportCatalog {
    pub catalog_path: PathBuf,
    pub reports: Vec<ReportDefinition>,
}

impl Serialize for ReportCatalog {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut result = serializer.serialize_struct("ReportCatalog", 3)?;
        result.serialize_field(
            "catalog_path",
            &crate::path_utils::to_forward_slash(&self.catalog_path),
        )?;
        result.serialize_field("report_count", &self.reports.len())?;
        result.serialize_field("reports", &self.reports)?;
        result.end()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportDefinition {
    pub id: String,
    pub kind: String,
    pub producer: String,
    pub required: bool,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub entrypoint: PathBuf,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub metadata: PathBuf,
}

#[derive(Deserialize)]
pub(super) struct CatalogDocument<T: Default> {
    pub report: Option<Vec<ReportDefinition>>,
    #[serde(default)]
    pub reporting: T,
}

#[derive(Deserialize, Default)]
pub(super) struct Reporting {
    #[serde(default)]
    pub templates: BTreeMap<String, TemplateEntry>,
}

#[derive(Deserialize)]
pub(super) struct TemplateEntry {
    pub source: Option<String>,
    pub path: Option<String>,
}

pub fn load_report_catalog(repo_root: &Path) -> Result<ReportCatalog, crate::ReportsError> {
    let catalog_path = repo_root.join(REPORT_CATALOG_RELATIVE_PATH);
    let contents = std::fs::read_to_string(&catalog_path).map_err(|source| {
        crate::error::config(
            sc_error::fill(REPORT_CATALOG_READ, &[&catalog_path.display()]),
            source,
        )
    })?;
    let document = toml::from_str::<CatalogDocument<Option<serde::de::IgnoredAny>>>(&contents)
        .map_err(|source| {
            crate::error::config(
                sc_error::fill(REPORT_CATALOG_PARSE, &[&catalog_path.display()]),
                source,
            )
        })?;

    let reports: Vec<ReportDefinition> = document.report.ok_or_else(|| {
        sc_composer::codes::err_config_parse(sc_error::fill(
            MUST_DEFINE_ONE,
            &[&REPORT_CATALOG_RELATIVE_PATH],
        ))
    })?;
    let mut seen_ids = BTreeSet::new();
    for report in &reports {
        super::output::validate_report_id(&report.id)
            .map_err(|source| crate::error::config(REPORT_CATALOG_OUTPUT.to_owned(), source))?;
        if report.kind != "custom"
            && !super::template_constants::FAMILIES
                .iter()
                .any(|(kind, _)| *kind == report.kind)
        {
            return Err(sc_composer::codes::err_config_parse(sc_error::fill(
                REPORT_USES_UNSUPPORTED,
                &[&report.id, &report.kind],
            )));
        }
        for (field, path) in [
            ("entrypoint", &report.entrypoint),
            ("metadata", &report.metadata),
        ] {
            if !is_normalized_relative_path(path) {
                return Err(sc_composer::codes::err_config_parse(sc_error::fill(
                    REPORT_FIELD_MUST,
                    &[&report.id, &field],
                )));
            }
        }
        if !seen_ids.insert(report.id.clone()) {
            return Err(sc_composer::codes::err_config_parse(sc_error::fill(
                DUPLICATE_REPORT_ID,
                &[&report.id, &REPORT_CATALOG_RELATIVE_PATH],
            )));
        }
    }
    Ok(ReportCatalog {
        catalog_path,
        reports,
    })
}

#[cfg(test)]
mod typed_source_tests {
    #[test]
    fn invalid_catalog_report_id_preserves_output_error_source() {
        use std::error::Error;
        let root = crate::fs_fixture::temp_root("catalog-output-source");
        crate::fs_fixture::write_file(
            &root.join(super::REPORT_CATALOG_RELATIVE_PATH),
            "[[report]]\nid = '../escape'\nkind = 'test'\nproducer = 'test'\nrequired = false\nentrypoint = 'reports/latest/test/index.html'\nmetadata = 'reports/latest/test/report.json'\n",
        );
        let error = super::load_report_catalog(&root).unwrap_err();
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        assert_eq!(error.class(), sc_composer::codes::CONFIG);
        assert_eq!(error.to_string(), "invalid report catalog output");
        assert!(
            error
                .source()
                .and_then(|source| source.downcast_ref::<sc_error::Error>())
                .is_some()
        );
    }
}
