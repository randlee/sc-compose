//! Shared YAML serialization for generated template headers.

use crate::{ConfigError, DiagnosticCode};
use serde::ser::{SerializeMap, Serializer};
use std::collections::BTreeMap;

pub(crate) struct TemplateHeader {
    pub(crate) pass: Option<u8>,
    pub(crate) required_variables: Vec<String>,
    pub(crate) defaults: BTreeMap<String, String>,
    pub(crate) json_escape_mode: Option<&'static str>,
}

impl serde::Serialize for TemplateHeader {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        if let Some(pass) = self.pass {
            map.serialize_entry("pass", &pass)?;
        }
        if self.pass.is_none() && self.required_variables.is_empty() {
            map.serialize_entry("required_variables", &Option::<()>::None)?;
        } else {
            map.serialize_entry("required_variables", &self.required_variables)?;
        }
        if self.pass.is_none()
            && let Some(mode) = self.json_escape_mode
        {
            map.serialize_entry("json_escape_mode", mode)?;
        }
        map.serialize_entry("defaults", &self.defaults)?;
        if self.pass.is_none() {
            map.serialize_entry("metadata", &BTreeMap::<String, String>::new())?;
        } else if let Some(mode) = self.json_escape_mode {
            map.serialize_entry("json_escape_mode", mode)?;
        }
        map.end()
    }
}

pub(crate) fn serialize_header(value: &impl serde::Serialize) -> Result<String, ConfigError> {
    serde_yaml::to_string(value).map_err(|error| {
        ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            "failed to serialize template-init header",
        )
        .with_source(error)
    })
}

pub(crate) fn single_pass_header(
    names: &[crate::VariableName],
    json: bool,
) -> Result<String, ConfigError> {
    let header = TemplateHeader {
        pass: None,
        required_variables: names.iter().map(|name| name.as_str().to_owned()).collect(),
        defaults: BTreeMap::new(),
        json_escape_mode: json.then_some("auto"),
    };
    let yaml = serialize_header(&header)?;
    // Preserve the shipped single-pass indentation and empty-list spelling.
    let yaml = yaml
        .lines()
        .map(|line| {
            if line.starts_with("- ") {
                format!("  {line}\n")
            } else if line == "required_variables: null" {
                "required_variables:\n".to_owned()
            } else {
                format!("{line}\n")
            }
        })
        .collect::<String>();
    Ok(format!("---\n{yaml}---\n"))
}
