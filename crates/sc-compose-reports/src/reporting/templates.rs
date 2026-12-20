use crate::messages::{
    REPO_TEMPLATE, REPORT_CATALOG_PARSE, REPORT_CATALOG_READ, REPORT_TEMPLATE_FAMILY,
    REPORT_TEMPLATE_PATH, REPORT_TEMPLATE_READ, REPORTING_TEMPLATES_MUST,
    REPORTING_TEMPLATES_MUST_2, TEMPLATE_MUST_END,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sc_composer::NamedTemplateAsset;
use serde_json::Value;

use crate::path_utils::{is_normalized_relative_path, to_forward_slash};
use crate::reporting::catalog::REPORT_CATALOG_RELATIVE_PATH;
use crate::reporting::report_context::ReportTemplateContext;

use super::template_constants::{FAMILIES, TEMPLATES};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTemplate {
    pub template_name: String,
    pub template_text: String,
    pub supporting_templates: Vec<NamedTemplateAsset>,
    pub output_extension: String,
    pub uses_report_context: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TemplateSelector {
    Shared { family: String },
    RepoPath(PathBuf),
}

pub fn resolve_template_selector(
    root: &Path,
    selector: &str,
) -> Result<ResolvedTemplate, crate::ReportsError> {
    match parse_template_selector(selector)? {
        TemplateSelector::Shared { family } => resolve_shared_family(&family),
        TemplateSelector::RepoPath(path) => resolve_repo_template(root, &path, false),
    }
}

pub fn resolve_template_family(
    root: &Path,
    family: &str,
) -> Result<ResolvedTemplate, crate::ReportsError> {
    let config_path = root.join(REPORT_CATALOG_RELATIVE_PATH);
    let selector = match std::fs::read_to_string(&config_path) {
        Ok(contents) => lookup_family_selector(&config_path, &contents, family)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => TemplateSelector::Shared {
            family: family.to_owned(),
        },
        Err(source) => {
            return Err(crate::error::config(
                sc_error::fill(REPORT_CATALOG_READ, &[&config_path.display()]),
                source,
            ));
        }
    };

    match selector {
        TemplateSelector::Shared { family } => resolve_shared_family(&family),
        TemplateSelector::RepoPath(path) => resolve_repo_template(root, &path, true),
    }
}

fn parse_template_selector(selector: &str) -> Result<TemplateSelector, crate::ReportsError> {
    if selector.is_empty() {
        return Err(sc_composer::codes::err_config_parse(
            "template selector must not be empty",
        ));
    }
    if let Some(family) = selector.strip_prefix("shared:") {
        if family.is_empty() {
            return Err(sc_composer::codes::err_config_parse(
                "shared template selector must include a family name",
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
) -> Result<TemplateSelector, crate::ReportsError> {
    let document = toml::from_str::<
        crate::reporting::catalog::CatalogDocument<crate::reporting::catalog::Reporting>,
    >(contents)
    .map_err(|source| {
        crate::error::config(
            sc_error::fill(REPORT_CATALOG_PARSE, &[&catalog_path.display()]),
            source,
        )
    })?;
    let Some(entry) = document.reporting.templates.get(family) else {
        return Ok(TemplateSelector::Shared {
            family: family.to_owned(),
        });
    };
    let (source, path) = (entry.source.as_deref(), entry.path.as_deref());
    match (source, path) {
        (Some(_), Some(_)) => Err(sc_composer::codes::err_config_parse(sc_error::fill(
            REPORTING_TEMPLATES_MUST,
            &[&family],
        ))),
        (Some(source), None) => parse_template_selector(source),
        (None, Some(path)) => Ok(TemplateSelector::RepoPath(PathBuf::from(path))),
        (None, None) => Err(sc_composer::codes::err_config_parse(sc_error::fill(
            REPORTING_TEMPLATES_MUST_2,
            &[&family],
        ))),
    }
}

fn resolve_shared_family(family: &str) -> Result<ResolvedTemplate, crate::ReportsError> {
    let (name, text) = FAMILIES
        .iter()
        .find(|(name, _)| *name == family)
        .and_then(|(_, template)| TEMPLATES.iter().find(|(name, _)| name == template))
        .ok_or_else(|| {
            sc_composer::codes::err_config_parse(sc_error::fill(
                REPORT_TEMPLATE_FAMILY,
                &[
                    &family,
                    &FAMILIES
                        .iter()
                        .map(|(name, _)| *name)
                        .collect::<Vec<_>>()
                        .join(", "),
                ],
            ))
        })?;
    Ok(ResolvedTemplate {
        template_name: (*name).to_owned(),
        template_text: (*text).to_owned(),
        supporting_templates: supporting_templates(),
        output_extension: "html".to_owned(),
        uses_report_context: true,
    })
}

fn resolve_repo_template(
    root: &Path,
    template_path: &Path,
    uses_report_context: bool,
) -> Result<ResolvedTemplate, crate::ReportsError> {
    if !is_normalized_relative_path(template_path) {
        return Err(sc_composer::codes::err_config_parse(sc_error::fill(
            REPORT_TEMPLATE_PATH,
            &[
                &template_path.display(),
                &"template path must be a normalized relative path",
            ],
        )));
    }
    let absolute = root.join(template_path);
    let template_text = std::fs::read_to_string(&absolute).map_err(|source| {
        crate::error::config(
            sc_error::fill(REPORT_TEMPLATE_READ, &[&absolute.display()]),
            source,
        )
    })?;
    let output_extension = output_extension_from_name(
        template_path
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or_else(|| {
                sc_composer::codes::err_config_parse(sc_error::fill(
                    REPORT_TEMPLATE_PATH,
                    &[
                        &template_path.display(),
                        &"template path must end in a UTF-8 filename",
                    ],
                ))
            })?,
    )?;
    Ok(ResolvedTemplate {
        template_name: sc_error::fill(REPO_TEMPLATE, &[&to_forward_slash(template_path)]),
        template_text,
        supporting_templates: supporting_templates(),
        output_extension,
        uses_report_context,
    })
}

fn output_extension_from_name(file_name: &str) -> Result<String, crate::ReportsError> {
    let stripped = file_name.strip_suffix(".j2").ok_or_else(|| {
        sc_composer::codes::err_config_parse(sc_error::fill(TEMPLATE_MUST_END, &[&file_name]))
    })?;
    Ok(Path::new(stripped)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("out")
        .to_owned())
}

fn supporting_templates() -> Vec<NamedTemplateAsset> {
    TEMPLATES
        .iter()
        .map(|(name, text)| NamedTemplateAsset {
            template_name: (*name).to_owned(),
            template_text: (*text).to_owned(),
        })
        .collect()
}

pub(super) fn render_context_map(context: &ReportTemplateContext) -> BTreeMap<String, Value> {
    let Value::Object(mut map) = serde_json::json!(context) else {
        unreachable!("report template context serializes as an object");
    };
    map.insert(
        "panel_body_text".to_owned(),
        context
            .panels
            .first()
            .map_or(Value::Null, |panel| Value::String(panel.body.clone())),
    );
    map.into_iter().collect()
}
