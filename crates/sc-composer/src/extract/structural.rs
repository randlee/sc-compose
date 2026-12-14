//! Shared structural matching with format-specific scalar equality and errors.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use super::{ExtractError, error, raw_text};
use crate::types::VariableName;

#[derive(Clone, Copy)]
pub(super) enum Format {
    Json,
    Toml,
    Yaml,
}

impl Format {
    fn label(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Toml => "TOML",
            Self::Yaml => "YAML",
        }
    }
    fn errors(self) -> &'static error::FormatErrors {
        match self {
            Self::Json => &error::JSON,
            Self::Toml => &error::TOML,
            Self::Yaml => &error::YAML,
        }
    }
    fn mapping(self) -> &'static str {
        match self {
            Self::Json => "object",
            Self::Toml => "table",
            Self::Yaml => "mapping",
        }
    }
    pub(super) fn reject_statements(self, source: &str) -> Result<(), ExtractError> {
        if source.contains("{%") || source.contains("{#") {
            return Err(self.errors().template.error(format!(
                "{} extraction does not support Jinja statements or comments",
                self.label()
            )));
        }
        Ok(())
    }
}

#[derive(PartialEq)]
pub(super) enum Scalar<'a> {
    Json(&'a serde_json::Value),
    Toml(&'a toml::Value),
    Yaml(&'a super::yaml::YamlScalar),
}

pub(super) enum Node<'a> {
    Null,
    Scalar(Scalar<'a>),
    String(&'a str),
    List(Vec<Self>),
    Map(Vec<(&'a str, Self)>),
}

impl<'a> Node<'a> {
    pub(super) fn json(value: &'a serde_json::Value) -> Self {
        match value {
            serde_json::Value::Null => Self::Null,
            serde_json::Value::String(value) => Self::String(value),
            serde_json::Value::Array(values) => Self::List(values.iter().map(Self::json).collect()),
            serde_json::Value::Object(values) => Self::Map(
                values
                    .iter()
                    .map(|(key, value)| (key.as_str(), Self::json(value)))
                    .collect(),
            ),
            value => Self::Scalar(Scalar::Json(value)),
        }
    }
    pub(super) fn toml(value: &'a toml::Value) -> Self {
        match value {
            toml::Value::String(value) => Self::String(value),
            toml::Value::Array(values) => Self::List(values.iter().map(Self::toml).collect()),
            toml::Value::Table(values) => Self::Map(
                values
                    .iter()
                    .map(|(key, value)| (key.as_str(), Self::toml(value)))
                    .collect(),
            ),
            value => Self::Scalar(Scalar::Toml(value)),
        }
    }
    pub(super) fn yaml(value: &'a super::yaml::YamlNode) -> Self {
        use super::yaml::{YamlNode, YamlScalar};
        match value {
            YamlNode::Other(YamlScalar::Null) => Self::Null,
            YamlNode::Other(value) => Self::Scalar(Scalar::Yaml(value)),
            YamlNode::String(value) => Self::String(value),
            YamlNode::Sequence(values) => Self::List(values.iter().map(Self::yaml).collect()),
            YamlNode::Mapping(values) => Self::Map(
                values
                    .iter()
                    .map(|(key, value)| (key.as_str(), Self::yaml(value)))
                    .collect(),
            ),
        }
    }
}

#[derive(Clone)]
pub(super) enum Segment {
    Key(String),
    Index(usize),
}

pub(super) struct Capture {
    pub(super) variable: VariableName,
    pub(super) path: Vec<Segment>,
    pub(super) rendered_text: String,
}

pub(super) struct Matched {
    pub(super) captures: Vec<Capture>,
    pub(super) compared_values: usize,
    format: Format,
    maximum: usize,
}

pub(super) fn match_document(
    template: &Node<'_>,
    rendered: &Node<'_>,
    format: Format,
    maximum: usize,
) -> Result<Matched, ExtractError> {
    let mut matched = Matched {
        captures: Vec::new(),
        compared_values: 0,
        format,
        maximum,
    };
    matched.walk(template, rendered, &[])?;
    Ok(matched)
}

impl Matched {
    fn walk(
        &mut self,
        template: &Node<'_>,
        rendered: &Node<'_>,
        path: &[Segment],
    ) -> Result<(), ExtractError> {
        match (template, rendered) {
            (Node::Map(template), Node::Map(rendered)) => self.map(template, rendered, path)?,
            (Node::List(template), Node::List(rendered)) => self.list(template, rendered, path)?,
            (Node::String(template), Node::String(rendered)) => {
                self.string(template, rendered, path)?;
            }
            (Node::String(_), Node::Scalar(_) | Node::Null)
                if matches!(self.format, Format::Yaml) =>
            {
                return Err(self
                    .format
                    .errors()
                    .value
                    .error("YAML placeholders are supported only in string scalar values"));
            }
            (Node::String(_), _) => {
                let kind = if matches!(self.format, Format::Yaml) {
                    "scalar"
                } else {
                    "value"
                };
                return Err(self.shape(
                    path,
                    format!("{} string {kind} changed type", self.format.label()),
                ));
            }
            (Node::Null, Node::Null) => self.compared_values += 1,
            (Node::Scalar(template), Node::Scalar(rendered)) if template == rendered => {
                self.compared_values += 1;
            }
            (Node::Null, _) => {
                return Err(self.shape(
                    path,
                    format!(
                        "{} null value does not match the known template",
                        self.format.label()
                    ),
                ));
            }
            _ => {
                return Err(self.shape(
                    path,
                    format!(
                        "{} value does not match the known template",
                        self.format.label()
                    ),
                ));
            }
        }
        Ok(())
    }

    fn shape(&self, path: &[Segment], message: impl Into<String>) -> ExtractError {
        self.format.errors().shape(&format_path(path), message)
    }

    fn map(
        &mut self,
        template: &[(&str, Node<'_>)],
        rendered: &[(&str, Node<'_>)],
        path: &[Segment],
    ) -> Result<(), ExtractError> {
        let rendered_by_key = rendered
            .iter()
            .map(|(key, value)| (*key, value))
            .collect::<HashMap<_, _>>();
        for (key, template_value) in template {
            self.reject_key(key, path)?;
            let rendered_value = rendered_by_key
                .get(key)
                .ok_or_else(|| self.format.errors().missing_path(&format_path(path), key))?;
            let child = path
                .iter()
                .cloned()
                .chain([Segment::Key((*key).to_owned())])
                .collect::<Vec<_>>();
            self.walk(template_value, rendered_value, &child)?;
        }
        let template_keys = template.iter().map(|(key, _)| *key).collect::<HashSet<_>>();
        if rendered.iter().any(|(key, _)| !template_keys.contains(key)) {
            return Err(self.shape(
                path,
                format!(
                    "{} {} keys do not match the known template",
                    self.format.label(),
                    self.format.mapping()
                ),
            ));
        }
        Ok(())
    }

    fn list(
        &mut self,
        template: &[Node<'_>],
        rendered: &[Node<'_>],
        path: &[Segment],
    ) -> Result<(), ExtractError> {
        if template.len() != rendered.len() {
            let kind = match self.format {
                Format::Toml
                    if template
                        .iter()
                        .chain(rendered)
                        .all(|value| matches!(value, Node::Map(_))) =>
                {
                    "array-of-tables"
                }
                Format::Yaml => "sequence",
                _ => "array",
            };
            return Err(self.shape(
                path,
                format!(
                    "{} {kind} length does not match the known template",
                    self.format.label()
                ),
            ));
        }
        for (index, (template, rendered)) in template.iter().zip(rendered).enumerate() {
            let child = path
                .iter()
                .cloned()
                .chain([Segment::Index(index)])
                .collect::<Vec<_>>();
            self.walk(template, rendered, &child)?;
        }
        Ok(())
    }

    fn string(
        &mut self,
        template: &str,
        rendered: &str,
        path: &[Segment],
    ) -> Result<(), ExtractError> {
        let errors = self.format.errors();
        let segments = raw_text::parse_raw_text_segments(template)
            .map_err(|error| errors.map_raw_text(error, &format_path(path)))?;
        let matched = raw_text::match_raw_text(&raw_text::RawTextMatchInput {
            segments: &segments,
            rendered_candidate: rendered,
        })
        .map_err(|error| errors.map_raw_text(error, &format_path(path)))?;
        self.compared_values += 1;
        if let Some(ambiguity) = matched.ambiguity {
            return Err(errors.ambiguity.error(raw_text::format_diagnostic_message(
                &ambiguity.message,
                ambiguity.span,
            )));
        }
        for capture in matched.captures {
            if self.captures.len() >= self.maximum {
                return Err(errors.input_limit.error(format!(
                    "{} extraction exceeded the maximum of {} occurrences",
                    self.format.label(),
                    self.maximum
                )));
            }
            if matches!(self.format, Format::Json) {
                debug_assert_eq!(&rendered[capture.span.clone()], capture.rendered_text);
            }
            self.captures.push(Capture {
                variable: capture.variable,
                path: path.to_owned(),
                rendered_text: capture.rendered_text,
            });
        }
        Ok(())
    }

    fn reject_key(&self, key: &str, path: &[Segment]) -> Result<(), ExtractError> {
        let errors = self.format.errors();
        let segments = raw_text::parse_raw_text_segments(key)
            .map_err(|error| errors.map_raw_text(error, &format_path(path)))?;
        if segments
            .iter()
            .any(|segment| matches!(segment, raw_text::RawTextSegment::Variable(_)))
        {
            let description = match self.format {
                Format::Json => "JSON object keys must be static strings",
                Format::Toml => "TOML table and value keys must be static",
                Format::Yaml => "YAML mapping keys must be static strings",
            };
            return Err(errors.value.error(format!(
                "{description}; placeholders in keys are unsupported"
            )));
        }
        Ok(())
    }
}

fn format_path(path: &[Segment]) -> String {
    let mut result = String::from("$");
    for segment in path {
        match segment {
            Segment::Key(key) => {
                let _ = write!(result, ".{key}");
            }
            Segment::Index(index) => {
                let _ = write!(result, "[{index}]");
            }
        }
    }
    result
}
