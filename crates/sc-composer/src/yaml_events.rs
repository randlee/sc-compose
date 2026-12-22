//! Shared YAML event decoder used by frontmatter, var files and extraction.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use saphyr_parser::{Event, Parser, ScalarStyle, Span, Tag};
use serde_json::Number;

/// How a decoder consumer treats YAML merge keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MergeKey {
    Reject,
    Plain,
}

/// Context-specific limits and key rules for the shared YAML decoder.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Policy {
    pub(crate) merge_key: MergeKey,
    /// Refuse what JSON cannot express: non-string keys, anchors, aliases and tags.
    pub(crate) json_subset: bool,
    pub(crate) root_only_duplicates: bool,
    pub(crate) max_open: usize,
    pub(crate) max_leaf: usize,
}

impl Policy {
    pub(crate) const VAR_FILE: Self = Self {
        merge_key: MergeKey::Reject,
        json_subset: false,
        root_only_duplicates: false,
        max_open: 128,
        max_leaf: 128,
    };
    pub(crate) const FRONTMATTER: Self = Self {
        merge_key: MergeKey::Plain,
        json_subset: false,
        root_only_duplicates: false,
        max_open: 128,
        max_leaf: 128,
    };
    pub(crate) const FRONTMATTER_ROOT_KEYS: Self = Self {
        root_only_duplicates: true,
        ..Self::FRONTMATTER
    };
    pub(crate) const EXTRACT: Self = Self {
        merge_key: MergeKey::Plain,
        json_subset: true,
        root_only_duplicates: false,
        max_open: 65,
        max_leaf: 64,
    };
}

/// A parsed YAML value retaining source scalar text and map-key types.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Yaml {
    Scalar(String, Resolved, SourceLocation),
    Seq(Vec<Yaml>, SourceLocation),
    Map(Vec<(Yaml, Yaml)>, SourceLocation),
    Tagged(String, Box<Yaml>, SourceLocation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SourceLocation {
    pub(crate) line: usize,
    pub(crate) column: usize,
}

impl SourceLocation {
    fn from_span(span: Span, offset: usize) -> Self {
        Self {
            line: span.start.line() + offset,
            column: span.start.col() + 1,
        }
    }
}

/// The YAML core-schema type resolved for a scalar.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Resolved {
    Null,
    Bool(bool),
    Int(Number),
    Float(f64),
    Str,
}

/// Decoder errors retain source location for consumer-specific diagnostic mapping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct YamlError {
    pub(crate) kind: YamlErrorKind,
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) path: String,
    detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum YamlErrorKind {
    Syntax,
    DuplicateKey(String),
    MultipleDocuments,
    UnresolvedAlias,
    TooDeep,
    TooManyNodes,
    OutOfRangeInteger(String),
    MergeKey,
    NonStringKey,
}

impl YamlError {
    pub(crate) fn new(kind: YamlErrorKind, line: usize, column: usize, path: String) -> Self {
        Self {
            kind,
            line: line.max(1),
            column: column.max(1),
            path,
            detail: None,
        }
    }

    pub(crate) fn reason(&self) -> String {
        match &self.kind {
            YamlErrorKind::DuplicateKey(key) => format!("duplicate YAML key {key:?}"),
            YamlErrorKind::MergeKey => "YAML merge keys are unsupported".to_owned(),
            YamlErrorKind::OutOfRangeInteger(value) => {
                format!("integer is outside the supported range: {value}")
            }
            YamlErrorKind::TooDeep => "YAML nesting exceeds the limit".to_owned(),
            YamlErrorKind::TooManyNodes => "YAML node limit exceeded".to_owned(),
            YamlErrorKind::UnresolvedAlias => "unresolved YAML alias".to_owned(),
            YamlErrorKind::MultipleDocuments => "multiple YAML documents".to_owned(),
            YamlErrorKind::NonStringKey => "YAML key is not a string".to_owned(),
            YamlErrorKind::Syntax => self
                .detail
                .as_deref()
                .unwrap_or("YAML syntax error")
                .to_owned(),
        }
    }
}

impl std::fmt::Display for YamlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} at line {}, column {}",
            self.reason(),
            self.line,
            self.column
        )
    }
}

impl std::error::Error for YamlError {}

impl Yaml {
    /// Convert a YAML value into the JSON-compatible input-value shape.
    pub(crate) fn into_input(self, path: &str) -> Result<serde_json::Value, YamlError> {
        match self {
            Self::Scalar(_, Resolved::Null, _) => Ok(serde_json::Value::Null),
            Self::Scalar(_, Resolved::Bool(value), _) => Ok(serde_json::Value::Bool(value)),
            Self::Scalar(_, Resolved::Int(value), _) => Ok(serde_json::Value::Number(value)),
            Self::Scalar(_, Resolved::Float(value), location) => Number::from_f64(value)
                .map(serde_json::Value::Number)
                .ok_or_else(|| {
                    YamlError::new(
                        YamlErrorKind::Syntax,
                        location.line,
                        location.column,
                        path.to_owned(),
                    )
                }),
            Self::Scalar(text, Resolved::Str, _) => Ok(serde_json::Value::String(text)),
            Self::Seq(items, _) => items
                .into_iter()
                .enumerate()
                .map(|(index, item)| item.into_input(&format!("{path}[{index}]")))
                .collect::<Result<Vec<_>, _>>()
                .map(serde_json::Value::Array),
            Self::Map(entries, _) => {
                let mut object = serde_json::Map::new();
                for (key, value) in entries {
                    let Self::Scalar(key, Resolved::Str, _) = key else {
                        let location = key.location();
                        return Err(YamlError::new(
                            YamlErrorKind::NonStringKey,
                            location.line,
                            location.column,
                            path.to_owned(),
                        ));
                    };
                    let mut child_path = path.to_owned();
                    push_key(&mut child_path, &key);
                    object.insert(key, value.into_input(&child_path)?);
                }
                Ok(serde_json::Value::Object(object))
            }
            Self::Tagged(_, value, _) => value.into_input(path),
        }
    }

    /// Convert a YAML value to JSON metadata using `serde_json` key conversion rules.
    pub(crate) fn into_metadata(self) -> serde_json::Value {
        match self {
            Self::Scalar(_, Resolved::Null, _) => serde_json::Value::Null,
            Self::Scalar(_, Resolved::Bool(value), _) => serde_json::Value::Bool(value),
            Self::Scalar(_, Resolved::Int(value), _) => serde_json::Value::Number(value),
            Self::Scalar(_, Resolved::Float(value), _) => {
                Number::from_f64(value).map_or(serde_json::Value::Null, serde_json::Value::Number)
            }
            Self::Scalar(text, Resolved::Str, _) => serde_json::Value::String(text),
            Self::Seq(items, _) => {
                serde_json::Value::Array(items.into_iter().map(Yaml::into_metadata).collect())
            }
            Self::Map(entries, _) => {
                let mut object = serde_json::Map::new();
                for (key, value) in entries {
                    object.insert(metadata_key(&key), value.into_metadata());
                }
                serde_json::Value::Object(object)
            }
            Self::Tagged(tag, value, _) => {
                let mut object = serde_json::Map::new();
                object.insert(format!("!{tag}"), value.into_metadata());
                serde_json::Value::Object(object)
            }
        }
    }
}

impl Yaml {
    pub(crate) fn location(&self) -> SourceLocation {
        match self {
            Self::Scalar(_, _, location)
            | Self::Seq(_, location)
            | Self::Map(_, location)
            | Self::Tagged(_, _, location) => *location,
        }
    }
}

fn metadata_key(key: &Yaml) -> String {
    match key {
        Yaml::Scalar(_, Resolved::Null, _) => "null".to_owned(),
        Yaml::Seq(_, _) | Yaml::Map(_, _) => key.clone().into_metadata().to_string(),
        Yaml::Tagged(_, value, _) => metadata_key(value),
        Yaml::Scalar(..) => key_text(key),
    }
}

/// Parse at most one YAML document with a caller-selected behavior policy.
pub(crate) fn parse(contents: &str, policy: Policy) -> Result<Option<Yaml>, YamlError> {
    parse_at(contents, policy, 1)
}

pub(crate) fn parse_at(
    contents: &str,
    policy: Policy,
    first_line: usize,
) -> Result<Option<Yaml>, YamlError> {
    let mut builder = Builder::new(policy, first_line - 1);
    for event in Parser::new_from_str(contents) {
        let (event, span) = event.map_err(|error| {
            let alias =
                policy.json_subset && contents.chars().nth(error.marker().index()) == Some('*');
            let mut mapped = YamlError::new(
                if alias {
                    YamlErrorKind::UnresolvedAlias
                } else {
                    YamlErrorKind::Syntax
                },
                error.marker().line() + builder.line_offset,
                error.marker().col() + 1,
                builder.current_path(None),
            );
            mapped.detail = Some(error.info().to_owned());
            mapped
        })?;
        if matches!(&event, Event::DocumentStart(_)) && builder.documents > 0 {
            return Err(builder.error(
                YamlErrorKind::MultipleDocuments,
                span.start.line() + builder.line_offset,
                span.start.col() + 1,
            ));
        }
        builder.event(event, span)?;
    }
    if let Some((line, column)) = builder.merge_key {
        return Err(builder.error(YamlErrorKind::MergeKey, line, column));
    }
    Ok(builder.root)
}

enum Frame {
    Sequence(usize, Option<Tag>, Vec<Yaml>, usize, SourceLocation),
    Mapping(
        usize,
        Option<Tag>,
        Vec<(Yaml, Yaml)>,
        Option<Yaml>,
        HashSet<String>,
        usize,
        SourceLocation,
    ),
}

impl Frame {
    fn tallest(&mut self) -> &mut usize {
        match self {
            Self::Sequence(_, _, _, height, _) | Self::Mapping(_, _, _, _, _, height, _) => height,
        }
    }
}

struct Builder {
    policy: Policy,
    line_offset: usize,
    stack: Vec<Frame>,
    anchors: HashMap<usize, (Yaml, usize)>,
    root: Option<Yaml>,
    documents: usize,
    nodes: usize,
    merge_key: Option<(usize, usize)>,
}

impl Builder {
    fn new(policy: Policy, line_offset: usize) -> Self {
        Self {
            policy,
            line_offset,
            stack: Vec::new(),
            anchors: HashMap::new(),
            root: None,
            documents: 0,
            nodes: 0,
            merge_key: None,
        }
    }

    fn error(&self, kind: YamlErrorKind, line: usize, column: usize) -> YamlError {
        let path = match &kind {
            YamlErrorKind::DuplicateKey(name) => self.current_path(Some(name)),
            _ => self.current_path(None),
        };
        YamlError::new(kind, line, column, path)
    }

    fn current_path(&self, extra: Option<&str>) -> String {
        let mut path = String::new();
        for frame in &self.stack {
            match frame {
                Frame::Sequence(_, _, items, _, _) => {
                    let _ = write!(path, "[{}]", items.len());
                }
                Frame::Mapping(_, _, _, Some(Yaml::Scalar(key, Resolved::Str, _)), _, _, _) => {
                    push_key(&mut path, key);
                }
                Frame::Mapping(_, _, _, Some(key), _, _, _) => {
                    let _ = write!(path, "[{}]", key_text(key));
                }
                Frame::Mapping(..) => {}
            }
        }
        if let Some(key) = extra {
            push_key(&mut path, key);
        }
        path
    }

    fn event(&mut self, event: Event<'_>, span: Span) -> Result<(), YamlError> {
        let line = span.start.line() + self.line_offset;
        let column = span.start.col() + 1;
        if self.policy.json_subset && has_anchor_alias_or_tag(&event) {
            return Err(self.error(YamlErrorKind::UnresolvedAlias, line, column));
        }
        match event {
            Event::DocumentStart(_) => self.documents += 1,
            Event::Scalar(text, style, anchor, tag) => {
                if self.at_key()
                    && style == ScalarStyle::Plain
                    && text == "<<"
                    && self.policy.merge_key == MergeKey::Reject
                {
                    self.merge_key.get_or_insert((line, column));
                }
                let value = self.scalar(&text, style, tag.as_deref(), line, column)?;
                self.place(value, 0, anchor, line, column)?;
            }
            Event::Alias(id) => {
                let (value, height) = self
                    .anchors
                    .get(&id)
                    .cloned()
                    .ok_or_else(|| self.error(YamlErrorKind::UnresolvedAlias, line, column))?;
                if self.stack.len() + height > self.policy.max_open {
                    return Err(self.error(YamlErrorKind::TooDeep, line, column));
                }
                self.nodes = self.nodes.saturating_add(weight(&value).saturating_sub(1));
                if self.nodes > 1_000_000 {
                    return Err(self.error(YamlErrorKind::TooManyNodes, line, column));
                }
                self.place(value, height, 0, line, column)?;
            }
            Event::SequenceStart(anchor, tag) => {
                self.open(
                    Frame::Sequence(
                        anchor,
                        tag.map(std::borrow::Cow::into_owned),
                        Vec::new(),
                        0,
                        SourceLocation::from_span(span, self.line_offset),
                    ),
                    line,
                    column,
                )?;
            }
            Event::MappingStart(anchor, tag) => {
                self.open(
                    Frame::Mapping(
                        anchor,
                        tag.map(std::borrow::Cow::into_owned),
                        Vec::new(),
                        None,
                        HashSet::new(),
                        0,
                        SourceLocation::from_span(span, self.line_offset),
                    ),
                    line,
                    column,
                )?;
            }
            Event::SequenceEnd | Event::MappingEnd => {
                let (anchor, tag, value, height) = match self.stack.pop() {
                    Some(Frame::Sequence(anchor, tag, items, height, location)) => {
                        (anchor, tag, Yaml::Seq(items, location), height)
                    }
                    Some(Frame::Mapping(anchor, tag, entries, _, _, height, location)) => {
                        (anchor, tag, Yaml::Map(entries, location), height)
                    }
                    None => return Err(self.error(YamlErrorKind::Syntax, line, column)),
                };
                let value = Self::wrap_collection(value, tag);
                self.place(value, height + 1, anchor, line, column)?;
            }
            Event::Nothing | Event::StreamStart | Event::StreamEnd | Event::DocumentEnd => {}
        }
        Ok(())
    }

    fn open(&mut self, frame: Frame, line: usize, column: usize) -> Result<(), YamlError> {
        if self.stack.len() >= self.policy.max_open {
            return Err(self.error(YamlErrorKind::TooDeep, line, column));
        }
        self.stack.push(frame);
        Ok(())
    }

    fn at_key(&self) -> bool {
        matches!(
            self.stack.last(),
            Some(Frame::Mapping(_, _, _, None, _, _, _))
        )
    }

    fn place(
        &mut self,
        value: Yaml,
        height: usize,
        anchor: usize,
        line: usize,
        column: usize,
    ) -> Result<(), YamlError> {
        self.nodes = self.nodes.saturating_add(1);
        if self.nodes > 1_000_000 {
            return Err(self.error(YamlErrorKind::TooManyNodes, line, column));
        }
        if anchor != 0 {
            self.anchors.insert(anchor, (value.clone(), height));
        }
        if let Some(frame) = self.stack.last_mut() {
            *frame.tallest() = (*frame.tallest()).max(height);
        }
        let at_root_mapping = self.stack.len() == 1;
        match self.stack.last_mut() {
            Some(Frame::Sequence(_, _, items, _, _)) => items.push(value),
            Some(Frame::Mapping(_, _, _, key @ None, seen, _, _)) => {
                if self.policy.json_subset && !matches!(value, Yaml::Scalar(_, Resolved::Str, _)) {
                    return Err(self.error(YamlErrorKind::NonStringKey, line, column));
                }
                if !self.policy.root_only_duplicates || at_root_mapping {
                    let signature = key_signature(&value);
                    if !seen.insert(signature) {
                        let name = key_text(&value);
                        return Err(self.error(YamlErrorKind::DuplicateKey(name), line, column));
                    }
                }
                *key = Some(value);
            }
            Some(Frame::Mapping(_, _, entries, key, _, _, _)) => {
                if let Some(key) = key.take() {
                    entries.push((key, value));
                } else {
                    return Err(self.error(YamlErrorKind::Syntax, line, column));
                }
            }
            None => self.root = Some(value),
        }
        Ok(())
    }

    fn scalar(
        &self,
        text: &str,
        style: ScalarStyle,
        tag: Option<&Tag>,
        line: usize,
        column: usize,
    ) -> Result<Yaml, YamlError> {
        if self.stack.len() > self.policy.max_leaf {
            return Err(self.error(YamlErrorKind::TooDeep, line, column));
        }
        let forced = tag.and_then(core_tag);
        let resolved = match forced {
            Some("bool") => bool_literal(text).map(Resolved::Bool),
            Some("int") => int_value(text).map_err(|kind| self.error(kind, line, column))?,
            Some("float") => float_literal(text).map(Resolved::Float),
            Some("null") => (!text.is_empty() && is_null(text)).then_some(Resolved::Null),
            None if style == ScalarStyle::Plain => {
                Some(resolve_plain(text).map_err(|kind| self.error(kind, line, column))?)
            }
            Some(_) | None => Some(Resolved::Str),
        };
        let Some(resolved) = resolved else {
            let mut error = self.error(YamlErrorKind::Syntax, line, column);
            error.detail = Some(sc_error::fill(
                crate::messages::TAGGED_SCALAR_INVALID,
                &[&text, &forced.unwrap_or_default()],
            ));
            return Err(error);
        };
        let location = SourceLocation { line, column };
        let value = Yaml::Scalar(text.to_owned(), resolved, location);
        Ok(wrap_tag(value, tag, location))
    }

    fn wrap_collection(value: Yaml, tag: Option<Tag>) -> Yaml {
        let Some(tag) = tag else { return value };
        if core_tag(&tag).is_some() {
            value
        } else {
            let location = value.location();
            Yaml::Tagged(tag.suffix, Box::new(value), location)
        }
    }
}

fn has_anchor_alias_or_tag(event: &Event<'_>) -> bool {
    match event {
        Event::Alias(_) => true,
        Event::Scalar(_, _, anchor, tag)
        | Event::SequenceStart(anchor, tag)
        | Event::MappingStart(anchor, tag) => *anchor != 0 || tag.is_some(),
        _ => false,
    }
}

fn core_tag(tag: &Tag) -> Option<&str> {
    if tag.is_yaml_core_schema() {
        Some(&tag.suffix)
    } else if tag.handle.is_empty() {
        tag.suffix.strip_prefix("tag:yaml.org,2002:")
    } else {
        None
    }
}

fn wrap_tag(value: Yaml, tag: Option<&Tag>, location: SourceLocation) -> Yaml {
    let Some(tag) = tag else { return value };
    if core_tag(tag).is_some() {
        value
    } else {
        Yaml::Tagged(tag.suffix.clone(), Box::new(value), location)
    }
}

fn weight(value: &Yaml) -> usize {
    1 + match value {
        Yaml::Seq(items, _) => items.iter().map(weight).sum(),
        Yaml::Map(entries, _) => entries
            .iter()
            .map(|(key, value)| weight(key) + weight(value))
            .sum(),
        Yaml::Tagged(_, value, _) => weight(value),
        Yaml::Scalar(..) => 0,
    }
}

fn key_signature(value: &Yaml) -> String {
    match value {
        Yaml::Scalar(_, Resolved::Null, _) => "null".to_owned(),
        Yaml::Scalar(_, Resolved::Bool(value), _) => format!("bool:{value}"),
        Yaml::Scalar(_, Resolved::Int(value), _) => format!("int:{value}"),
        Yaml::Scalar(_, Resolved::Float(value), _) => format!("float:{:016x}", value.to_bits()),
        Yaml::Scalar(text, Resolved::Str, _) => format!("str:{text:?}"),
        Yaml::Seq(items, _) => format!(
            "seq:[{}]",
            items
                .iter()
                .map(key_signature)
                .collect::<Vec<_>>()
                .join(",")
        ),
        Yaml::Map(entries, _) => {
            let mut entries = entries
                .iter()
                .map(|(key, value)| format!("{}=>{}", key_signature(key), key_signature(value)))
                .collect::<Vec<_>>();
            entries.sort_unstable();
            format!("map:{{{}}}", entries.join(","))
        }
        Yaml::Tagged(_, value, _) => key_signature(value),
    }
}

fn key_text(value: &Yaml) -> String {
    match value {
        Yaml::Scalar(text, Resolved::Str, _) => text.clone(),
        Yaml::Scalar(_, Resolved::Null, _) => "null".to_owned(),
        Yaml::Scalar(_, Resolved::Bool(value), _) => value.to_string(),
        Yaml::Scalar(_, Resolved::Int(value), _) => value.to_string(),
        Yaml::Scalar(_, Resolved::Float(value), _) => value.to_string(),
        Yaml::Seq(_, _) | Yaml::Map(_, _) => format!("{value:?}"),
        Yaml::Tagged(_, value, _) => key_text(value),
    }
}

/// Append one mapping key to a diagnostic path: dotted when plain, otherwise `["key"]`.
fn push_key(path: &mut String, key: &str) {
    if key.is_empty() || key.contains(['.', '[', ']', '"']) {
        let _ = write!(path, "[{}]", serde_json::Value::from(key));
    } else {
        if !path.is_empty() {
            path.push('.');
        }
        path.push_str(key);
    }
}

/// Parse one YAML mapping into JSON values; merge keys are ordinary, aliases expand, tags wrap, and non-finite floats are null.
/// # Errors
/// `Ok(None)` for a document that is invalid or has a non-mapping root (checked before keys); an error message for a non-string top-level key only.
pub fn parse_yaml_mapping(
    text: &str,
) -> Result<Option<serde_json::Map<String, serde_json::Value>>, &'static str> {
    let Ok(Some(Yaml::Map(entries, _))) = parse(text, Policy::FRONTMATTER) else {
        return Ok(None);
    };
    entries
        .into_iter()
        .try_fold(serde_json::Map::new(), |mut mapping, (key, value)| {
            let Yaml::Scalar(key, Resolved::Str, _) = key else {
                return Err("metadata keys must be strings");
            };
            mapping.insert(key, value.into_metadata());
            Ok(mapping)
        })
        .map(Some)
}

fn int_value(text: &str) -> Result<Option<Resolved>, YamlErrorKind> {
    let Some((negative, radix, digits)) = int_literal(text) else {
        return Ok(None);
    };
    integer(negative, radix, digits)
        .map(|value| Some(Resolved::Int(value)))
        .ok_or_else(|| YamlErrorKind::OutOfRangeInteger(text.to_owned()))
}

fn resolve_plain(text: &str) -> Result<Resolved, YamlErrorKind> {
    if is_null(text) {
        return Ok(Resolved::Null);
    }
    if let Some(value) = bool_literal(text) {
        return Ok(Resolved::Bool(value));
    }
    if let Some(value) = int_value(text)? {
        return Ok(value);
    }
    Ok(float_literal(text).map_or(Resolved::Str, Resolved::Float))
}

/// Whether the decoder resolves a plain scalar as a string.
pub(crate) fn plain_scalar_is_string(text: &str) -> bool {
    matches!(resolve_plain(text), Ok(Resolved::Str))
}

/// Parse an integer literal with the shared i64/u64 range contract.
pub(super) fn integer(negative: bool, radix: u32, digits: &str) -> Option<Number> {
    let magnitude = u128::from_str_radix(digits, radix).ok()?;
    if negative {
        i64::try_from(-i128::try_from(magnitude).ok()?)
            .ok()
            .map(Number::from)
    } else {
        u64::try_from(magnitude).ok().map(Number::from)
    }
}

pub(super) fn int_literal(text: &str) -> Option<(bool, u32, &str)> {
    let (negative, rest) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = rest.strip_prefix(prefix) {
            return (!digits.is_empty() && digits.chars().all(|c| c.is_digit(radix)))
                .then_some((negative, radix, digits));
        }
    }
    let decimal = !rest.is_empty()
        && rest.bytes().all(|b| b.is_ascii_digit())
        && (rest.len() == 1 || !rest.starts_with('0'));
    decimal.then_some((negative, 10, rest))
}

fn float_literal(text: &str) -> Option<f64> {
    let unsigned = match text.strip_prefix('+') {
        Some(rest) if rest.starts_with(['+', '-']) => return None,
        Some(rest) => rest,
        None => text,
    };
    match (text, unsigned) {
        (_, ".inf" | ".Inf" | ".INF") => Some(f64::INFINITY),
        ("-.inf" | "-.Inf" | "-.INF", _) => Some(f64::NEG_INFINITY),
        (".nan" | ".NaN" | ".NAN", _) => Some(f64::NAN),
        _ => {
            let leading_zero = unsigned.strip_prefix('-').unwrap_or(unsigned);
            let digits_only = leading_zero.len() > 1
                && leading_zero.starts_with('0')
                && leading_zero.bytes().all(|b| b.is_ascii_digit());
            (!digits_only)
                .then(|| {
                    unsigned
                        .parse::<f64>()
                        .ok()
                        .filter(|value| value.is_finite())
                })
                .flatten()
        }
    }
}

fn is_null(text: &str) -> bool {
    matches!(text, "" | "~" | "null" | "Null" | "NULL")
}

fn bool_literal(text: &str) -> Option<bool> {
    match text {
        "true" | "True" | "TRUE" => Some(true),
        "false" | "False" | "FALSE" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Policy, Resolved, Yaml, YamlErrorKind, int_literal, integer, parse};

    #[test]
    fn integer_range_is_exact_and_never_rounds_through_float() {
        assert_eq!(
            integer(false, 10, "18446744073709551615")
                .unwrap()
                .to_string(),
            "18446744073709551615"
        );
        assert_eq!(
            integer(true, 10, "9223372036854775808")
                .unwrap()
                .to_string(),
            "-9223372036854775808"
        );
        assert!(integer(false, 10, "18446744073709551616").is_none());
        let (negative, radix, digits) = int_literal("0x1F").unwrap();
        assert_eq!(integer(negative, radix, digits).unwrap().to_string(), "31");
    }

    #[test]
    fn preserves_source_order_and_scalar_text() {
        let Yaml::Map(entries, _) = parse("z: 0x1F\na: 1.50\n", Policy::VAR_FILE)
            .unwrap()
            .unwrap()
        else {
            panic!("mapping expected")
        };
        assert!(matches!(&entries[0].0, Yaml::Scalar(key, Resolved::Str, _) if key == "z"));
        assert!(
            matches!(&entries[0].1, Yaml::Scalar(text, Resolved::Int(value), _) if text == "0x1F" && value == &31.into())
        );
        assert!(
            matches!(&entries[1].1, Yaml::Scalar(text, Resolved::Float(value), _) if text == "1.50" && value.to_bits() == 1.5_f64.to_bits())
        );
    }

    #[test]
    fn merge_key_policy_rejects_or_keeps_plain_key() {
        let source = "item: {<<: {name: Ada}}";
        assert!(matches!(
            parse(source, Policy::VAR_FILE).unwrap_err().kind,
            YamlErrorKind::MergeKey
        ));
        let Yaml::Map(root, _) = parse(source, Policy::FRONTMATTER).unwrap().unwrap() else {
            panic!("mapping expected")
        };
        let Yaml::Map(item, _) = &root[0].1 else {
            panic!("nested mapping expected")
        };
        assert!(matches!(&item[0].0, Yaml::Scalar(key, Resolved::Str, _) if key == "<<"));
    }

    #[test]
    fn duplicate_detection_uses_resolved_key_identity() {
        assert!(matches!(
            parse("a: 1\n\"a\": 2\n", Policy::VAR_FILE)
                .unwrap_err()
                .kind,
            YamlErrorKind::DuplicateKey(_)
        ));
        assert!(matches!(
            parse("1: a\n1.0: b\n", Policy::VAR_FILE).unwrap().unwrap(),
            Yaml::Map(_, _)
        ));
    }

    #[test]
    fn extraction_rejects_typed_keys_at_the_key_position() {
        assert!(matches!(
            parse("1: x\ntrue: y\n", Policy::EXTRACT).unwrap_err().kind,
            YamlErrorKind::NonStringKey
        ));
    }

    #[test]
    fn second_document_is_rejected_after_the_first_document_parses() {
        assert!(matches!(
            parse("a: 1\n---\nb: 2\n", Policy::VAR_FILE)
                .unwrap_err()
                .kind,
            YamlErrorKind::MultipleDocuments
        ));
        assert!(matches!(
            parse("a: [\n---\nb: 2\n", Policy::VAR_FILE)
                .unwrap_err()
                .kind,
            YamlErrorKind::Syntax
        ));
    }

    #[test]
    fn core_tags_match_legacy_scalar_and_collection_values() {
        let cases = [
            ("!!str", serde_json::json!("")),
            ("!c", serde_json::Value::Null),
            ("!!timestamp 2020-01-01", serde_json::json!("2020-01-01")),
            ("!!foo 5", serde_json::json!("5")),
            ("!!map [1]", serde_json::json!([1])),
            ("!!seq {a: 1}", serde_json::json!({"a": 1})),
            ("!!omap [x: 1]", serde_json::json!([{"x": 1}])),
            ("!<tag:yaml.org,2002:str> 012.0", serde_json::json!("012.0")),
            ("!<tag:yaml.org,2002:int> \"7\"", serde_json::json!(7)),
        ];
        for policy in [Policy::VAR_FILE, Policy::FRONTMATTER] {
            for (source, expected) in &cases {
                let value = parse(source, policy).unwrap_or_else(|e| panic!("{source}: {e}"));
                assert_eq!(
                    value.unwrap().into_input("").unwrap(),
                    *expected,
                    "{source}"
                );
            }
            for source in ["!!int x", "!!bool x", "!!null x", "!!null"] {
                assert!(parse(source, policy).is_err(), "{source}");
            }
        }
    }

    #[test]
    fn custom_tagged_collection_keeps_its_start_location() {
        let value = parse("item: !custom [1, 2]\n", Policy::VAR_FILE)
            .unwrap()
            .unwrap();
        let Yaml::Map(entries, _) = value else {
            panic!("expected map")
        };
        let Yaml::Tagged(_, _, location) = &entries[0].1 else {
            panic!("expected tag")
        };
        assert_eq!((location.line, location.column), (1, 7));
    }

    #[test]
    fn combined_alias_depth_counts_expanded_nesting() {
        let mut source = String::from("base: &base []\nvalue: ");
        source.push_str(&"[".repeat(126));
        source.push_str("*base");
        source.push_str(&"]".repeat(126));
        parse(&source, Policy::VAR_FILE).unwrap();

        let mut too_deep = String::from("base: &base []\nvalue: ");
        too_deep.push_str(&"[".repeat(127));
        too_deep.push_str("*base");
        too_deep.push_str(&"]".repeat(127));
        assert!(matches!(
            parse(&too_deep, Policy::VAR_FILE).unwrap_err().kind,
            YamlErrorKind::TooDeep
        ));
    }

    #[test]
    fn public_yaml_mapping_decoder_classifies_root_and_key_errors() {
        assert_eq!(
            super::parse_yaml_mapping("title: Example\n"),
            Ok(Some(
                serde_json::json!({"title": "Example"})
                    .as_object()
                    .unwrap()
                    .clone()
            ))
        );
        assert_eq!(super::parse_yaml_mapping("- a\n"), Ok(None));
        assert_eq!(
            super::parse_yaml_mapping("1: a\n"),
            Err("metadata keys must be strings")
        );
        assert_eq!(super::parse_yaml_mapping("a: 1\na: 2\n"), Ok(None));
        assert_eq!(super::parse_yaml_mapping("a: 1\n---\nb: 2\n"), Ok(None));
        assert_eq!(
            super::parse_yaml_mapping("a: {~: x}\n"),
            Ok(Some(
                serde_json::json!({"a": {"null": "x"}})
                    .as_object()
                    .unwrap()
                    .clone()
            ))
        );
    }

    #[test]
    fn duplicate_key_path_quotes_a_dotted_key() {
        let error = parse("\"a.b\": 1\n\"a.b\": 2\n", Policy::VAR_FILE).unwrap_err();
        assert_eq!(error.kind, YamlErrorKind::DuplicateKey("a.b".to_owned()));
        assert_eq!(error.path, "[\"a.b\"]");
    }
}
