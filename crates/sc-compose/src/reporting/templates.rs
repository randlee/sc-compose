use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sc_composer::{
    LoadedTemplateRequest, NamedTemplateAsset, RenderError, RenderedArtifact,
    render_loaded_template,
};
use serde_json::Value;
use toml::Value as TomlValue;

use crate::path_utils::validate_relative_path;
use crate::reporting::catalog::REPORT_CATALOG_RELATIVE_PATH;
use crate::reporting::report_context::{ReportTemplateContext, stable_path_key};

const BASE_REPORT_TEMPLATE_NAME: &str = "base/report.html.j2";
const DIAGRAM_REPORT_TEMPLATE_NAME: &str = "diagram/report.html.j2";
const BASE_REPORT_TEMPLATE_TEXT: &str =
    include_str!("../../assets/reports/templates/base/report.html.j2");
const DIAGRAM_REPORT_TEMPLATE_TEXT: &str =
    include_str!("../../assets/reports/templates/diagram/report.html.j2");

const EVIDENCE_FAMILY_NAMES: &[&str] = &["lint", "test", "smoke"];
const PUBLIC_INTERFACE_FAMILY_NAMES: &[&str] = &["public_api", "cli", "icd"];
const DIAGRAM_FAMILY_NAMES: &[&str] = &["diagram", "state_machine", "sql_query"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedTemplate {
    pub(crate) template_name: String,
    pub(crate) template_text: String,
    pub(crate) supporting_templates: Vec<NamedTemplateAsset>,
    pub(crate) output_extension: String,
    pub(crate) uses_report_context: bool,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum TemplateError {
    #[error("failed to read report catalog {}: {source}", path.display())]
    ReadCatalog {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to parse report catalog {}: {source}", path.display())]
    ParseCatalog {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },
    #[error("{0}")]
    InvalidCatalog(String),
    #[error("{0}")]
    InvalidSelector(String),
    #[error("unknown shared template family '{family}'; supported families: {}", supported.join(", "))]
    UnknownSharedFamily {
        family: String,
        supported: Vec<&'static str>,
    },
    #[error("failed to read report template {}: {source}", path.display())]
    ReadTemplate {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("invalid report template path {}: {message}", path.display())]
    InvalidTemplatePath { path: PathBuf, message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TemplateSelector {
    Shared { family: String },
    RepoPath(PathBuf),
}

pub(crate) fn resolve_template_selector(
    root: &Path,
    selector: &str,
) -> Result<ResolvedTemplate, TemplateError> {
    match parse_template_selector(selector)? {
        TemplateSelector::Shared { family } => resolve_shared_family(&family),
        TemplateSelector::RepoPath(path) => resolve_repo_template(root, &path, false),
    }
}

pub(crate) fn resolve_template_family(
    root: &Path,
    family: &str,
) -> Result<ResolvedTemplate, TemplateError> {
    let config_path = root.join(REPORT_CATALOG_RELATIVE_PATH);
    let selector = match std::fs::read_to_string(&config_path) {
        Ok(contents) => lookup_family_selector(&config_path, &contents, family)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => TemplateSelector::Shared {
            family: family.to_owned(),
        },
        Err(source) => {
            return Err(TemplateError::ReadCatalog {
                path: config_path,
                source,
            });
        }
    };

    match selector {
        TemplateSelector::Shared { family } => resolve_shared_family(&family),
        TemplateSelector::RepoPath(path) => resolve_repo_template(root, &path, true),
    }
}

pub(crate) fn render_shared_report(
    template: &ResolvedTemplate,
    context: &ReportTemplateContext,
) -> Result<RenderedArtifact, RenderError> {
    render_loaded_template(LoadedTemplateRequest {
        template_name: template.template_name.clone(),
        template_text: template.template_text.clone(),
        context: render_context_map(context),
        supporting_templates: template.supporting_templates.clone(),
    })
}

fn parse_template_selector(selector: &str) -> Result<TemplateSelector, TemplateError> {
    if selector.is_empty() {
        return Err(TemplateError::InvalidSelector(
            "template selector must not be empty".to_owned(),
        ));
    }
    if let Some(family) = selector.strip_prefix("shared:") {
        if family.is_empty() {
            return Err(TemplateError::InvalidSelector(
                "shared template selector must include a family name".to_owned(),
            ));
        }
        return Ok(TemplateSelector::Shared {
            family: family.to_owned(),
        });
    }
    Ok(TemplateSelector::RepoPath(PathBuf::from(selector)))
}

fn lookup_family_selector(
    catalog_path: &Path,
    contents: &str,
    family: &str,
) -> Result<TemplateSelector, TemplateError> {
    let document =
        toml::from_str::<TomlValue>(contents).map_err(|source| TemplateError::ParseCatalog {
            path: catalog_path.to_path_buf(),
            source: Box::new(source),
        })?;
    let Some(table) = document
        .get("reporting")
        .and_then(TomlValue::as_table)
        .and_then(|table| table.get("templates"))
        .and_then(TomlValue::as_table)
        .and_then(|table| table.get(family))
        .and_then(TomlValue::as_table)
    else {
        return Ok(TemplateSelector::Shared {
            family: family.to_owned(),
        });
    };

    let source = table.get("source").and_then(TomlValue::as_str);
    let path = table.get("path").and_then(TomlValue::as_str);
    match (source, path) {
        (Some(_), Some(_)) => Err(TemplateError::InvalidCatalog(format!(
            "reporting.templates.{family} must not define both 'source' and 'path'"
        ))),
        (Some(source), None) => parse_template_selector(source),
        (None, Some(path)) => Ok(TemplateSelector::RepoPath(PathBuf::from(path))),
        (None, None) => Err(TemplateError::InvalidCatalog(format!(
            "reporting.templates.{family} must define either 'source' or 'path'"
        ))),
    }
}

fn resolve_shared_family(family: &str) -> Result<ResolvedTemplate, TemplateError> {
    let (name, text) = if EVIDENCE_FAMILY_NAMES.contains(&family)
        || PUBLIC_INTERFACE_FAMILY_NAMES.contains(&family)
    {
        (BASE_REPORT_TEMPLATE_NAME, BASE_REPORT_TEMPLATE_TEXT)
    } else if DIAGRAM_FAMILY_NAMES.contains(&family) {
        (DIAGRAM_REPORT_TEMPLATE_NAME, DIAGRAM_REPORT_TEMPLATE_TEXT)
    } else {
        let mut supported = Vec::new();
        supported.extend_from_slice(EVIDENCE_FAMILY_NAMES);
        supported.extend_from_slice(PUBLIC_INTERFACE_FAMILY_NAMES);
        supported.extend_from_slice(DIAGRAM_FAMILY_NAMES);
        return Err(TemplateError::UnknownSharedFamily {
            family: family.to_owned(),
            supported,
        });
    };
    Ok(ResolvedTemplate {
        template_name: name.to_owned(),
        template_text: text.to_owned(),
        supporting_templates: supporting_templates(),
        output_extension: "html".to_owned(),
        uses_report_context: true,
    })
}

fn resolve_repo_template(
    root: &Path,
    template_path: &Path,
    uses_report_context: bool,
) -> Result<ResolvedTemplate, TemplateError> {
    let normalized =
        validate_relative_path(template_path).map_err(|()| TemplateError::InvalidTemplatePath {
            path: template_path.to_path_buf(),
            message: "template path must be a normalized relative path".to_owned(),
        })?;
    let absolute = root.join(&normalized);
    let template_text =
        std::fs::read_to_string(&absolute).map_err(|source| TemplateError::ReadTemplate {
            path: absolute.clone(),
            source,
        })?;
    let output_extension = output_extension_from_name(
        normalized
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or_else(|| TemplateError::InvalidTemplatePath {
                path: normalized.clone(),
                message: "template path must end in a UTF-8 filename".to_owned(),
            })?,
    )?;
    Ok(ResolvedTemplate {
        template_name: format!("repo-template-{}", stable_path_key(&normalized)),
        template_text,
        supporting_templates: supporting_templates(),
        output_extension,
        uses_report_context,
    })
}

fn output_extension_from_name(file_name: &str) -> Result<String, TemplateError> {
    let stripped = file_name.strip_suffix(".j2").ok_or_else(|| {
        TemplateError::InvalidSelector(format!("template '{file_name}' must end with .j2"))
    })?;
    Ok(Path::new(stripped)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("out")
        .to_owned())
}

fn supporting_templates() -> Vec<NamedTemplateAsset> {
    vec![
        NamedTemplateAsset {
            template_name: BASE_REPORT_TEMPLATE_NAME.to_owned(),
            template_text: BASE_REPORT_TEMPLATE_TEXT.to_owned(),
        },
        NamedTemplateAsset {
            template_name: DIAGRAM_REPORT_TEMPLATE_NAME.to_owned(),
            template_text: DIAGRAM_REPORT_TEMPLATE_TEXT.to_owned(),
        },
    ]
}

fn render_context_map(context: &ReportTemplateContext) -> BTreeMap<String, Value> {
    let value =
        serde_json::to_value(context).expect("report context contains only JSON-compatible values");
    let mut map: BTreeMap<String, Value> =
        serde_json::from_value(value).expect("report context serializes as an object");
    map.insert(
        "panel_body_text".to_owned(),
        context
            .panels
            .first()
            .map_or(Value::Null, |panel| Value::String(panel.body.clone())),
    );
    map
}

#[cfg(test)]
mod context_tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::render_context_map;
    use crate::reporting::report_context::{ReportPanel, ReportTemplateContext};

    #[test]
    fn shared_family_templates_preserve_exact_assets_and_error_order() {
        for family in [
            "lint",
            "test",
            "smoke",
            "public_api",
            "cli",
            "icd",
            "diagram",
            "state_machine",
            "sql_query",
        ] {
            let diagram = ["diagram", "state_machine", "sql_query"].contains(&family);
            let resolved = super::resolve_shared_family(family).expect("known family");
            let (name, text) = if diagram {
                (
                    super::DIAGRAM_REPORT_TEMPLATE_NAME,
                    super::DIAGRAM_REPORT_TEMPLATE_TEXT,
                )
            } else {
                (
                    super::BASE_REPORT_TEMPLATE_NAME,
                    super::BASE_REPORT_TEMPLATE_TEXT,
                )
            };
            assert_eq!(resolved.template_name, name);
            assert_eq!(resolved.template_text.as_bytes(), text.as_bytes());
            assert_eq!(resolved.supporting_templates, super::supporting_templates());
            assert_eq!(resolved.output_extension, "html");
            assert!(resolved.uses_report_context);
        }
        let error = super::resolve_shared_family("missing").unwrap_err();
        assert!(
            matches!(error, super::TemplateError::UnknownSharedFamily { ref family, ref supported } if family == "missing" && supported == &["lint", "test", "smoke", "public_api", "cli", "icd", "diagram", "state_machine", "sql_query"])
        );
    }

    #[test]
    fn template_context_preserves_fields_and_primary_body() {
        let panel = ReportPanel {
            panel_id: "id".into(),
            title: "panel".into(),
            body: "first body".into(),
            copy_text: "copy".into(),
            copy_json: Some("{\"ok\":true}".into()),
            fragment_href: None,
        };
        let context = ReportTemplateContext {
            title: "report".into(),
            panels: vec![
                panel.clone(),
                ReportPanel {
                    body: "second".into(),
                    ..panel
                },
            ],
            report_metadata: Some(BTreeMap::from([("nested".into(), json!([1, true]))])),
        };
        assert_eq!(
            json!(render_context_map(&context)),
            json!({
                "title": "report",
                "panels": [
                    {"panel_id":"id", "title":"panel", "body":"first body", "copy_text":"copy", "copy_json":"{\"ok\":true}", "fragment_href":null},
                    {"panel_id":"id", "title":"panel", "body":"second", "copy_text":"copy", "copy_json":"{\"ok\":true}", "fragment_href":null}
                ],
                "panel_body_text": "first body",
                "report_metadata": {"nested": [1, true]}
            })
        );
    }

    #[test]
    fn template_context_without_panels_or_metadata_uses_nulls() {
        let context = ReportTemplateContext {
            title: "empty".into(),
            panels: vec![],
            report_metadata: None,
        };
        assert_eq!(
            json!(render_context_map(&context)),
            json!({
                "title": "empty", "panels": [], "panel_body_text": null, "report_metadata": null
            })
        );
    }
}
