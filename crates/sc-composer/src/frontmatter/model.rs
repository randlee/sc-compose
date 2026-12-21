//! Public frontmatter models and the raw YAML schema consumed by normalization.

use std::collections::{BTreeMap, BTreeSet};

use crate::details::ErrorExt;
use crate::diagnostics::Diagnostic;
use crate::renderer::JsonEscapeMode;
use crate::types::{InputValue, MetadataValue, VariableName, default_pass_number};
use crate::yaml_events::{Resolved, Yaml};

/// Typed YAML frontmatter parsed from a template header.
#[derive(Clone, Debug, PartialEq)]
pub struct Frontmatter {
    pub(super) pass_number: u8,
    pub(super) has_explicit_pass_number: bool,
    pub(super) has_variable_schema: bool,
    pub(super) declared_variables: BTreeSet<VariableName>,
    pub(super) required_variables: Vec<VariableName>,
    pub(super) defaults: BTreeMap<VariableName, InputValue>,
    pub(super) metadata: BTreeMap<String, MetadataValue>,
    pub(super) json_escape_mode: Option<JsonEscapeMode>,
    pub(super) diagnostics: Vec<Diagnostic>,
}

impl Default for Frontmatter {
    fn default() -> Self {
        Self {
            pass_number: default_pass_number(),
            has_explicit_pass_number: false,
            has_variable_schema: false,
            declared_variables: BTreeSet::new(),
            required_variables: Vec::new(),
            defaults: BTreeMap::new(),
            metadata: BTreeMap::new(),
            json_escape_mode: None,
            diagnostics: Vec::new(),
        }
    }
}

impl Frontmatter {
    /// Create an empty frontmatter value.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Return the declared pass number for this header.
    #[must_use]
    pub fn pass_number(&self) -> u8 {
        self.pass_number
    }

    /// Borrow the normalized required-variable declarations.
    #[must_use]
    pub fn required_variables(&self) -> &[VariableName] {
        &self.required_variables
    }

    /// Whether this header explicitly declares a variable schema, even if empty.
    #[must_use]
    pub const fn has_variable_schema(&self) -> bool {
        self.has_variable_schema
    }

    /// Borrow valid names explicitly declared in the variables mapping.
    #[must_use]
    pub fn declared_variables(&self) -> &BTreeSet<VariableName> {
        &self.declared_variables
    }

    /// Borrow normalized default values.
    #[must_use]
    pub fn defaults(&self) -> &BTreeMap<VariableName, InputValue> {
        &self.defaults
    }

    /// Borrow descriptive metadata values.
    #[must_use]
    pub fn metadata(&self) -> &BTreeMap<String, MetadataValue> {
        &self.metadata
    }

    /// Return the optional JSON interpolation mode declared by this header.
    #[must_use]
    pub fn json_escape_mode(&self) -> Option<JsonEscapeMode> {
        self.json_escape_mode
    }

    /// Borrow non-fatal diagnostics produced while normalizing frontmatter.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    pub(crate) const fn has_explicit_pass_number(&self) -> bool {
        self.has_explicit_pass_number
    }
}

/// Parsed template document with stacked frontmatter passes and the raw body.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedTemplate {
    pub(super) passes: Vec<Frontmatter>,
    pub(super) body: String,
}

impl ParsedTemplate {
    /// Borrow the outermost parsed frontmatter if one existed.
    #[must_use]
    pub fn frontmatter(&self) -> Option<&Frontmatter> {
        self.passes.first()
    }

    /// Borrow all parsed stacked frontmatter passes in outer-to-inner order.
    #[must_use]
    pub fn passes(&self) -> &[Frontmatter] {
        &self.passes
    }

    /// Borrow the normalized body content without frontmatter delimiters.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }
}

#[derive(Debug, Default)]
pub(super) struct RawFrontmatter {
    pub(super) pass: Option<u8>,
    pub(super) required_variables: Declared<Vec<String>>,
    pub(super) variables: Declared<BTreeMap<String, RawVariable>>,
    pub(super) defaults: Declared<BTreeMap<String, Yaml>>,
    pub(super) input_defaults: Declared<BTreeMap<String, Yaml>>,
    pub(super) metadata: BTreeMap<String, MetadataValue>,
    pub(super) json_escape_mode: Option<JsonEscapeMode>,
}

#[derive(Debug)]
pub(super) struct Declared<T> {
    pub(super) present: bool,
    pub(super) value: T,
}

impl<T: Default> Default for Declared<T> {
    fn default() -> Self {
        Self {
            present: false,
            value: T::default(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct RawVariable {
    pub(super) required: bool,
}

impl RawFrontmatter {
    pub(super) fn from_yaml(value: Option<Yaml>) -> Result<Option<Self>, crate::ComposeError> {
        let Some(value) = value else {
            return Ok(None);
        };
        let Yaml::Map(entries, _) = value else {
            return Err(parse_error());
        };
        let mut raw = Self::default();
        for (key, value) in entries {
            let Yaml::Scalar(name, Resolved::Str, _) = key else {
                continue;
            };
            match name.as_str() {
                "pass" => raw.pass = parse_pass(value)?,
                "required_variables" => {
                    raw.required_variables = Declared::new(parse_required(value)?);
                }
                "variables" => raw.variables = Declared::new(parse_variables(value)?),
                "defaults" => raw.defaults = Declared::new(parse_defaults(value)?),
                "input_defaults" => raw.input_defaults = Declared::new(parse_defaults(value)?),
                "metadata" => raw.metadata = parse_metadata(value)?,
                "json_escape_mode" => raw.json_escape_mode = parse_mode(value)?,
                _ => {}
            }
        }
        Ok(Some(raw))
    }
}

impl<T> Declared<T> {
    fn new(value: T) -> Self {
        Self {
            present: true,
            value,
        }
    }
}

fn parse_required(value: Yaml) -> Result<Vec<String>, crate::ComposeError> {
    match value {
        Yaml::Scalar(text, Resolved::Null, _) if text.is_empty() => Ok(Vec::new()),
        Yaml::Seq(items, _) => items.into_iter().map(source_text).collect(),
        _ => Err(parse_error()),
    }
}

fn parse_variables(value: Yaml) -> Result<BTreeMap<String, RawVariable>, crate::ComposeError> {
    let entries = entries(value)?;
    let mut variables = BTreeMap::new();
    for (key, value) in entries {
        let name = source_text(key)?;
        let Yaml::Map(fields, _) = value else {
            return Err(parse_error());
        };
        let mut required = false;
        for (field, value) in fields {
            if matches!(field, Yaml::Scalar(ref name, Resolved::Str, _) if name == "required") {
                let Yaml::Scalar(_, Resolved::Bool(value), _) = value else {
                    return Err(parse_error());
                };
                required = value;
            }
        }
        variables.insert(name, RawVariable { required });
    }
    Ok(variables)
}

fn parse_defaults(value: Yaml) -> Result<BTreeMap<String, Yaml>, crate::ComposeError> {
    let entries = entries(value)?;
    let mut defaults = BTreeMap::new();
    for (key, value) in entries {
        defaults.insert(source_text(key)?, value);
    }
    Ok(defaults)
}

fn parse_metadata(value: Yaml) -> Result<BTreeMap<String, MetadataValue>, crate::ComposeError> {
    let entries = entries(value)?;
    let mut metadata = BTreeMap::new();
    for (key, value) in entries {
        let key = source_text(key)?;
        let value = value.into_metadata().map_err(|_error| parse_error())?;
        metadata.insert(key, MetadataValue::from(value));
    }
    Ok(metadata)
}

fn parse_pass(value: Yaml) -> Result<Option<u8>, crate::ComposeError> {
    match value {
        Yaml::Scalar(_, Resolved::Null, _) => Ok(None),
        Yaml::Scalar(_, Resolved::Int(value), _) => value
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .map(Some)
            .ok_or_else(parse_error),
        _ => Err(parse_error()),
    }
}

fn parse_mode(value: Yaml) -> Result<Option<JsonEscapeMode>, crate::ComposeError> {
    match value {
        Yaml::Scalar(_, Resolved::Null, _) => Ok(None),
        Yaml::Scalar(text, Resolved::Str, _) => match text.as_str() {
            "legacy" => Ok(Some(JsonEscapeMode::Legacy)),
            "auto" => Ok(Some(JsonEscapeMode::Auto)),
            _ => Err(parse_error()),
        },
        _ => Err(parse_error()),
    }
}

fn entries(value: Yaml) -> Result<Vec<(Yaml, Yaml)>, crate::ComposeError> {
    match value {
        Yaml::Scalar(text, Resolved::Null, _) if text.is_empty() => Ok(Vec::new()),
        Yaml::Map(entries, _) => Ok(entries),
        _ => Err(parse_error()),
    }
}

fn source_text(value: Yaml) -> Result<String, crate::ComposeError> {
    match value {
        Yaml::Scalar(text, _, _) => Ok(text),
        Yaml::Tagged(_, value, _) => source_text(*value),
        Yaml::Seq(_, _) | Yaml::Map(_, _) => Err(parse_error()),
    }
}

fn parse_error() -> crate::ComposeError {
    crate::codes::err_config_parse("failed to parse YAML frontmatter").with_recovery_hint(
        crate::RecoveryHint::new(crate::RecoveryHintKind::ReviewConfiguration {
            key: "frontmatter".to_owned(),
        }),
    )
}
