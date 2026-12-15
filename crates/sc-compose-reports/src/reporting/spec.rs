use crate::messages::{FAILED_TO_PARSE, FAILED_TO_READ, FAILED_TO_RENDER};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::ErrorDetail;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ReportsError;
use crate::reporting::init::ReportsSmokeResult;
use crate::reporting::mermaid::render_mermaid;
use crate::reporting::output::{FinalizeReportRequest, validate_report_id};
use crate::reporting::path::{canonicalize_root, resolve_relative_path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecHeader {
    pub kind: String,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub renderer_targets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ReportSpecMetadata {
    #[serde(default)]
    pub owners: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub renderer_targets: Vec<String>,
    #[serde(default)]
    pub sets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateMachineState {
    pub id: String,
    pub label: Option<String>,
    #[serde(default)]
    pub terminal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateMachineTransition {
    pub from: String,
    pub to: String,
    pub event: Option<String>,
    pub guard: Option<String>,
    pub actor: Option<String>,
    pub effect: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateMachineSpec {
    pub spec: SpecHeader,
    pub states: Vec<StateMachineState>,
    #[serde(default)]
    pub transitions: Vec<StateMachineTransition>,
    #[serde(default)]
    pub metadata: ReportSpecMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqlQuerySpec {
    pub spec: SpecHeader,
    #[serde(flatten)]
    pub(crate) query: SqlQueryFields,
    #[serde(default)]
    pub metadata: ReportSpecMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct RawSqlQuerySpec {
    spec: SpecHeader,
    sql_query: SqlQueryFields,
    #[serde(default)]
    metadata: ReportSpecMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SqlQueryFields {
    pub(crate) purpose: String,
    #[serde(default)]
    pub(crate) tables_read: Vec<String>,
    #[serde(default)]
    pub(crate) tables_written: Vec<String>,
    #[serde(default)]
    pub(crate) filters: Vec<String>,
    #[serde(default)]
    pub(crate) ordering: Vec<String>,
    pub(crate) cardinality: String,
    #[serde(default)]
    pub(crate) transactional_assumptions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReportSpec {
    StateMachine(StateMachineSpec),
    SqlQuery(SqlQuerySpec),
}

#[derive(Debug, thiserror::Error)]
pub enum ReportSpecError {
    #[error("failed to parse semantic spec TOML")]
    ParseToml(#[source] toml::de::Error),
    #[error("unsupported semantic spec kind '{0}'")]
    UnsupportedKind(String),
    #[error("failed to serialize semantic spec JSON")]
    SerializeJson(#[source] serde_json::Error),
}

pub fn parse_report_spec(raw_source: &str) -> Result<Option<ReportSpec>, ReportSpecError> {
    let document = toml::from_str::<toml::Table>(raw_source).map_err(ReportSpecError::ParseToml)?;
    let Some(spec_table) = document.get("spec").and_then(toml::Value::as_table) else {
        return Ok(None);
    };
    let Some(kind) = spec_table.get("kind").and_then(toml::Value::as_str) else {
        return Ok(None);
    };

    match kind {
        "state_machine" => toml::from_str::<StateMachineSpec>(raw_source)
            .map(ReportSpec::StateMachine)
            .map(Some)
            .map_err(ReportSpecError::ParseToml),
        "sql_query" => toml::from_str::<RawSqlQuerySpec>(raw_source)
            .map(|raw| {
                ReportSpec::SqlQuery(SqlQuerySpec {
                    spec: raw.spec,
                    query: raw.sql_query,
                    metadata: raw.metadata,
                })
            })
            .map(Some)
            .map_err(ReportSpecError::ParseToml),
        other => Err(ReportSpecError::UnsupportedKind(other.to_owned())),
    }
}

pub fn run_render_spec_report(
    root: &Path,
    spec_path: &Path,
    archive: bool,
) -> Result<ReportsSmokeResult, ReportsError> {
    let workspace_root = canonicalize_root(root)?;
    let (absolute_spec_path, spec) = load_report_spec(&workspace_root, spec_path)?;
    let mermaid = render_mermaid(&spec).map_err(|error| {
        ReportsError::config(ErrorDetail::new(error).context(sc_composer::fill(
            FAILED_TO_RENDER,
            &[&absolute_spec_path.display()],
        )))
    })?;
    let entrypoint =
        crate::reporting::output::latest_report_root(spec.report_id()).join("index.mmd");
    let absolute_output = workspace_root.join(&entrypoint);
    crate::path_utils::write_creating_parent(&absolute_output, mermaid.as_bytes())
        .map_err(|error| ReportsError::render_write(ErrorDetail::new(error)))?;

    let materialized = crate::reporting::init::finalize_with_context(
        &workspace_root,
        &FinalizeReportRequest {
            report_id: spec.report_id().to_owned(),
            kind: spec.kind_name().to_owned(),
            status: "pass".to_owned(),
            entrypoint: entrypoint.clone(),
            artifacts: vec![entrypoint],
            archive,
        },
        "failed to materialize semantic spec outputs",
    )?;
    Ok(ReportsSmokeResult {
        report: materialized,
        warnings: Vec::new(),
    })
}

fn load_report_spec(
    workspace_root: &Path,
    spec_path: &Path,
) -> Result<(PathBuf, ReportSpec), ReportsError> {
    let absolute_spec_path = resolve_relative_path(workspace_root, spec_path)?;
    let raw_source = std::fs::read_to_string(&absolute_spec_path).map_err(|error| {
        ReportsError::config(ErrorDetail::new(error).context(sc_composer::fill(
            FAILED_TO_READ,
            &[&absolute_spec_path.display()],
        )))
    })?;
    let Some(spec) = parse_report_spec(&raw_source).map_err(|error| {
        ReportsError::config(ErrorDetail::new(error).context(sc_composer::fill(
            FAILED_TO_PARSE,
            &[&absolute_spec_path.display()],
        )))
    })?
    else {
        return Err(ReportsError::config(ErrorDetail::new(
            "semantic spec must define [spec] with supported kind",
        )));
    };

    validate_report_id(spec.report_id())
        .map_err(|error| ReportsError::config(ErrorDetail::new(error)))?;
    Ok((absolute_spec_path, spec))
}

impl ReportSpec {
    pub fn report_id(&self) -> &str {
        match self {
            Self::StateMachine(spec) => &spec.spec.id,
            Self::SqlQuery(spec) => &spec.spec.id,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::StateMachine(spec) => &spec.spec.title,
            Self::SqlQuery(spec) => &spec.spec.title,
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::StateMachine(_) => "state_machine",
            Self::SqlQuery(_) => "sql_query",
        }
    }

    pub fn renderer_targets(&self) -> Vec<String> {
        match self {
            Self::StateMachine(spec) => merge_renderer_targets(&spec.spec, &spec.metadata),
            Self::SqlQuery(spec) => merge_renderer_targets(&spec.spec, &spec.metadata),
        }
    }

    pub fn report_metadata(&self) -> Result<BTreeMap<String, Value>, ReportSpecError> {
        let mut metadata = BTreeMap::new();
        metadata.insert("title".to_owned(), Value::String(self.title().to_owned()));
        metadata.insert(
            "spec_kind".to_owned(),
            Value::String(self.kind_name().to_owned()),
        );
        metadata.insert(
            "spec_id".to_owned(),
            Value::String(self.report_id().to_owned()),
        );
        metadata.insert(
            "renderer_targets".to_owned(),
            serde_json::to_value(self.renderer_targets())
                .map_err(ReportSpecError::SerializeJson)?,
        );
        let spec_json = serde_json::to_value(self).map_err(ReportSpecError::SerializeJson)?;
        metadata.insert("copy_json".to_owned(), spec_json);
        Ok(metadata)
    }

    pub fn sets(&self) -> Option<Vec<String>> {
        let sets = match self {
            Self::StateMachine(spec) => &spec.metadata.sets,
            Self::SqlQuery(spec) => &spec.metadata.sets,
        };
        if sets.is_empty() {
            None
        } else {
            Some(sets.clone())
        }
    }
}

fn merge_renderer_targets(spec: &SpecHeader, metadata: &ReportSpecMetadata) -> Vec<String> {
    if !metadata.renderer_targets.is_empty() {
        return metadata.renderer_targets.clone();
    }
    spec.renderer_targets.clone()
}
