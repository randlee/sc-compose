//! Shared structural matching with format-specific scalar equality and errors.

use crate::messages::{
    EXTRACTION_DOES_NOT, EXTRACTION_EXCEEDED_THE, KEYS_DO_NOT, LENGTH_DOES_NOT,
    PLACEHOLDERS_IN_KEYS, STRING_CHANGED_TYPE, VALUE_DOES_NOT,
};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use super::{ComposeError, error, raw_text};
use crate::types::VariableName;

#[derive(Clone, Copy)]
pub(super) enum Format {
    Json,
    Toml,
    Yaml,
}

impl Format {
    pub(super) fn errors(self) -> &'static error::FormatErrors {
        match self {
            Self::Json => &error::JSON,
            Self::Toml => &error::TOML,
            Self::Yaml => &error::YAML,
        }
    }
    pub(super) fn reject_statements(self, source: &str) -> Result<(), ComposeError> {
        if source.contains("{%") || source.contains("{#") {
            return Err(self
                .errors()
                .template
                .error(sc_error::fill(EXTRACTION_DOES_NOT, &[&self.errors().name])));
        }
        Ok(())
    }
}

#[derive(PartialEq)]
pub(super) enum Scalar<'a> {
    Json(&'a serde_json::Value),
    Toml(&'a toml::Value),
    /// Canonical text of a YAML bool or number: `1` and `1.0` share one, `NaN` equals `NaN`.
    Yaml(String),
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
    pub(super) fn yaml(value: &'a crate::yaml_events::Yaml) -> Self {
        use crate::yaml_events::{Resolved, Yaml};
        match value {
            Yaml::Scalar(_, Resolved::Null, _) => Self::Null,
            Yaml::Scalar(_, Resolved::Bool(value), _) => {
                Self::Scalar(Scalar::Yaml(value.to_string()))
            }
            Yaml::Scalar(_, Resolved::Int(value), _) => {
                Self::Scalar(Scalar::Yaml(value.to_string()))
            }
            Yaml::Scalar(_, Resolved::Float(value), _) => {
                Self::Scalar(Scalar::Yaml(value.to_string()))
            }
            Yaml::Scalar(text, Resolved::Str, _) => Self::String(text),
            Yaml::Seq(values, _) => Self::List(values.iter().map(Self::yaml).collect()),
            Yaml::Map(values, _) => Self::Map(
                values
                    .iter()
                    .map(|(key, value)| {
                        let Yaml::Scalar(key, ..) = key else {
                            unreachable!("Policy::EXTRACT refuses non-string keys")
                        };
                        (key.as_str(), Self::yaml(value))
                    })
                    .collect(),
            ),
            Yaml::Tagged(_, value, _) => Self::yaml(value),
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
) -> Result<Matched, ComposeError> {
    let mut matched = Matched {
        captures: Vec::new(),
        compared_values: 0,
        format,
        maximum,
    };
    matched.walk(template, rendered, &mut Vec::new())?;
    Ok(matched)
}

impl Matched {
    fn walk(
        &mut self,
        template: &Node<'_>,
        rendered: &Node<'_>,
        path: &mut Vec<Segment>,
    ) -> Result<(), ComposeError> {
        match (template, rendered) {
            (Node::Map(template), Node::Map(rendered)) => self.map(template, rendered, path)?,
            (Node::List(template), Node::List(rendered)) => self.list(template, rendered, path)?,
            (Node::String(template), Node::String(rendered)) => {
                self.string(template, rendered, path)?;
            }
            (Node::String(_), _) => {
                let kind = if matches!(self.format, Format::Yaml) {
                    "scalar"
                } else {
                    "value"
                };
                return Err(self.shape(
                    path,
                    sc_error::fill(STRING_CHANGED_TYPE, &[&self.format.errors().name, &kind]),
                ));
            }
            (Node::Null, Node::Null) => self.compared_values += 1,
            (Node::Scalar(template), Node::Scalar(rendered)) if template == rendered => {
                self.compared_values += 1;
            }
            _ => {
                return Err(self.shape(
                    path,
                    sc_error::fill(VALUE_DOES_NOT, &[&self.format.errors().name]),
                ));
            }
        }
        Ok(())
    }

    fn shape(&self, path: &[Segment], message: impl Into<String>) -> ComposeError {
        self.format.errors().shape(&format_path(path), message)
    }

    fn map(
        &mut self,
        template: &[(&str, Node<'_>)],
        rendered: &[(&str, Node<'_>)],
        path: &mut Vec<Segment>,
    ) -> Result<(), ComposeError> {
        let rendered_by_key = rendered
            .iter()
            .map(|(key, value)| (*key, value))
            .collect::<HashMap<_, _>>();
        for (key, template_value) in template {
            self.reject_key(key, path)?;
            let rendered_value = rendered_by_key
                .get(key)
                .ok_or_else(|| self.format.errors().missing_path(&format_path(path), key))?;
            path.push(Segment::Key((*key).to_owned()));
            self.walk(template_value, rendered_value, path)?;
            path.pop();
        }
        let template_keys = template.iter().map(|(key, _)| *key).collect::<HashSet<_>>();
        if rendered.iter().any(|(key, _)| !template_keys.contains(key)) {
            return Err(self.shape(
                path,
                sc_error::fill(
                    KEYS_DO_NOT,
                    &[
                        &self.format.errors().name,
                        &self.format.errors().missing_key_kind,
                    ],
                ),
            ));
        }
        Ok(())
    }

    fn list(
        &mut self,
        template: &[Node<'_>],
        rendered: &[Node<'_>],
        path: &mut Vec<Segment>,
    ) -> Result<(), ComposeError> {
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
                sc_error::fill(LENGTH_DOES_NOT, &[&self.format.errors().name, &kind]),
            ));
        }
        for (index, (template, rendered)) in template.iter().zip(rendered).enumerate() {
            path.push(Segment::Index(index));
            self.walk(template, rendered, path)?;
            path.pop();
        }
        Ok(())
    }

    fn string(
        &mut self,
        template: &str,
        rendered: &str,
        path: &[Segment],
    ) -> Result<(), ComposeError> {
        let errors = self.format.errors();
        let segments = raw_text::parse_raw_text_segments(template)
            .map_err(|error| errors.map_raw_text(error, &format_path(path)))?;
        let matched = raw_text::match_raw_text(&raw_text::RawTextMatchInput {
            segments: &segments,
            rendered_candidate: rendered,
        })
        .map_err(|error| errors.map_raw_text(error, &format_path(path)))?;
        self.compared_values += 1;
        for capture in matched.captures {
            if self.captures.len() >= self.maximum {
                return Err(errors.input_limit.error(sc_error::fill(
                    EXTRACTION_EXCEEDED_THE,
                    &[&self.format.errors().name, &self.maximum],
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

    fn reject_key(&self, key: &str, path: &[Segment]) -> Result<(), ComposeError> {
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
            return Err(errors
                .value
                .error(sc_error::fill(PLACEHOLDERS_IN_KEYS, &[&description])));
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
