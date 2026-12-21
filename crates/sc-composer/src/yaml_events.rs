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
    pub(crate) string_keys: bool,
    pub(crate) tagged_empty: bool,
    pub(crate) max_open: usize,
    pub(crate) max_leaf: usize,
}

impl Policy {
    pub(crate) const VAR_FILE: Self = Self {
        merge_key: MergeKey::Reject,
        string_keys: false,
        tagged_empty: false,
        max_open: 128,
        max_leaf: 128,
    };
    pub(crate) const FRONTMATTER: Self = Self {
        merge_key: MergeKey::Plain,
        string_keys: false,
        tagged_empty: true,
        max_open: 128,
        max_leaf: 128,
    };
    pub(crate) const EXTRACT: Self = Self {
        merge_key: MergeKey::Plain,
        string_keys: true,
        tagged_empty: false,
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
    line: usize,
    column: usize,
}

impl SourceLocation {
    fn from_span(span: Span) -> Self {
        Self {
            line: span.start.line(),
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
}

impl std::fmt::Display for YamlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            YamlErrorKind::DuplicateKey(key) => write!(f, "duplicate YAML key {key:?}"),
            YamlErrorKind::MergeKey => f.write_str("YAML merge keys are unsupported"),
            YamlErrorKind::OutOfRangeInteger(value) => {
                write!(f, "integer is outside the supported range: {value}")
            }
            YamlErrorKind::TooDeep => f.write_str("YAML nesting exceeds the limit"),
            YamlErrorKind::TooManyNodes => f.write_str("YAML node limit exceeded"),
            YamlErrorKind::UnresolvedAlias => f.write_str("unresolved YAML alias"),
            YamlErrorKind::MultipleDocuments => f.write_str("multiple YAML documents"),
            YamlErrorKind::NonStringKey => f.write_str("YAML key is not a string"),
            YamlErrorKind::Syntax => {
                f.write_str(self.detail.as_deref().unwrap_or("YAML syntax error"))
            }
        }?;
        write!(f, " at line {}, column {}", self.line, self.column)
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
                    let child_path = if key.is_empty() || key.contains(['.', '[', ']', '"']) {
                        format!("{path}[{}]", serde_json::Value::from(key.as_str()))
                    } else if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{path}.{key}")
                    };
                    object.insert(key, value.into_input(&child_path)?);
                }
                Ok(serde_json::Value::Object(object))
            }
            Self::Tagged(_, value, _) => value.into_input(path),
        }
    }

    /// Convert a YAML value to JSON metadata using `serde_json` key conversion rules.
    pub(crate) fn into_metadata(self) -> Result<serde_json::Value, YamlErrorKind> {
        match self {
            Self::Scalar(_, Resolved::Null, _) => Ok(serde_json::Value::Null),
            Self::Scalar(_, Resolved::Bool(value), _) => Ok(serde_json::Value::Bool(value)),
            Self::Scalar(_, Resolved::Int(value), _) => Ok(serde_json::Value::Number(value)),
            Self::Scalar(_, Resolved::Float(value), _) => {
                Ok(Number::from_f64(value)
                    .map_or(serde_json::Value::Null, serde_json::Value::Number))
            }
            Self::Scalar(text, Resolved::Str, _) => Ok(serde_json::Value::String(text)),
            Self::Seq(items, _) => items
                .into_iter()
                .map(Yaml::into_metadata)
                .collect::<Result<Vec<_>, _>>()
                .map(serde_json::Value::Array),
            Self::Map(entries, _) => {
                let mut object = serde_json::Map::new();
                for (key, value) in entries {
                    object.insert(metadata_key(&key)?, value.into_metadata()?);
                }
                Ok(serde_json::Value::Object(object))
            }
            Self::Tagged(tag, value, _) => {
                let mut object = serde_json::Map::new();
                object.insert(format!("!{tag}"), value.into_metadata()?);
                Ok(serde_json::Value::Object(object))
            }
        }
    }
}

impl Yaml {
    fn location(&self) -> SourceLocation {
        match self {
            Self::Scalar(_, _, location)
            | Self::Seq(_, location)
            | Self::Map(_, location)
            | Self::Tagged(_, _, location) => *location,
        }
    }
}

fn metadata_key(key: &Yaml) -> Result<String, YamlErrorKind> {
    match &key {
        Yaml::Scalar(_, Resolved::Null, _) | Yaml::Seq(_, _) | Yaml::Map(_, _) => {
            Err(YamlErrorKind::NonStringKey)
        }
        Yaml::Tagged(_, value, _) => metadata_key(value),
        Yaml::Scalar(..) => Ok(key_text(key)),
    }
}

/// Parse at most one YAML document with a caller-selected behavior policy.
pub(crate) fn parse(contents: &str, policy: Policy) -> Result<Option<Yaml>, YamlError> {
    let mut builder = Builder::new(policy);
    for event in Parser::new_from_str(contents) {
        let (event, span) = event.map_err(|error| {
            let mut mapped = YamlError::new(
                YamlErrorKind::Syntax,
                error.marker().line(),
                error.marker().col() + 1,
                builder.current_path(None),
            );
            mapped.detail = Some(error.to_string());
            mapped
        })?;
        if matches!(&event, Event::DocumentStart(_)) && builder.documents > 0 {
            return Err(builder.error(
                YamlErrorKind::MultipleDocuments,
                span.start.line(),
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
    stack: Vec<Frame>,
    anchors: HashMap<usize, (Yaml, usize)>,
    root: Option<Yaml>,
    documents: usize,
    nodes: usize,
    merge_key: Option<(usize, usize)>,
}

impl Builder {
    fn new(policy: Policy) -> Self {
        Self {
            policy,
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
                    let plain = !key.is_empty() && !key.contains(['.', '[', ']', '"']);
                    if plain {
                        if !path.is_empty() {
                            path.push('.');
                        }
                        path.push_str(key);
                    } else {
                        let _ = write!(path, "[{}]", serde_json::Value::from(key.as_str()));
                    }
                }
                Frame::Mapping(_, _, _, Some(key), _, _, _) => {
                    let _ = write!(path, "[{}]", key_text(key));
                }
                Frame::Mapping(..) => {}
            }
        }
        if let Some(key) = extra {
            if !path.is_empty() {
                path.push('.');
            }
            path.push_str(key);
        }
        path
    }

    fn event(&mut self, event: Event<'_>, span: Span) -> Result<(), YamlError> {
        let line = span.start.line();
        let column = span.start.col() + 1;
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
                        SourceLocation::from_span(span),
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
                        SourceLocation::from_span(span),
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
                let value = self.wrap_collection(value, tag, line, column)?;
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
        match self.stack.last_mut() {
            Some(Frame::Sequence(_, _, items, _, _)) => items.push(value),
            Some(Frame::Mapping(_, _, _, key @ None, seen, _, _)) => {
                if self.policy.string_keys && !matches!(value, Yaml::Scalar(_, Resolved::Str, _)) {
                    return Err(self.error(YamlErrorKind::NonStringKey, line, column));
                }
                let signature = key_signature(&value);
                if !seen.insert(signature) {
                    let name = key_text(&value);
                    return Err(self.error(YamlErrorKind::DuplicateKey(name), line, column));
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
        let forced = tag
            .filter(|tag| tag.is_yaml_core_schema())
            .map(|tag| tag.suffix.as_str());
        if self.policy.tagged_empty
            && tag.is_some()
            && text.is_empty()
            && style == ScalarStyle::Plain
        {
            return Err(self.error(YamlErrorKind::Syntax, line, column));
        }
        let resolved = match forced {
            Some("bool") => bool_literal(text).map(Resolved::Bool),
            Some("int") => match int_literal(text) {
                Some((negative, radix, digits)) => Some(Resolved::Int(
                    integer(negative, radix, digits).ok_or_else(|| {
                        self.error(
                            YamlErrorKind::OutOfRangeInteger(text.to_owned()),
                            line,
                            column,
                        )
                    })?,
                )),
                None => return Err(self.error(YamlErrorKind::Syntax, line, column)),
            },
            Some("float") => float_literal(text).map(Resolved::Float),
            Some("null") => (!text.is_empty() && is_null(text)).then_some(Resolved::Null),
            Some("str" | "binary") => Some(Resolved::Str),
            Some("map" | "seq" | "set") => {
                return Err(self.error(YamlErrorKind::Syntax, line, column));
            }
            Some(_) => None,
            None if style == ScalarStyle::Plain => Some(resolve_plain(text, self, line, column)?),
            None => Some(Resolved::Str),
        };
        let Some(resolved) = resolved else {
            return Err(self.error(YamlErrorKind::Syntax, line, column));
        };
        let location = SourceLocation { line, column };
        let value = Yaml::Scalar(text.to_owned(), resolved, location);
        Ok(wrap_tag(value, tag, location))
    }

    fn wrap_collection(
        &self,
        value: Yaml,
        tag: Option<Tag>,
        line: usize,
        column: usize,
    ) -> Result<Yaml, YamlError> {
        let Some(tag) = tag else { return Ok(value) };
        if tag.is_yaml_core_schema() {
            let valid = matches!(
                (&value, tag.suffix.as_str()),
                (Yaml::Map(_, _), "map" | "set") | (Yaml::Seq(_, _), "seq")
            );
            return valid
                .then_some(value)
                .ok_or_else(|| self.error(YamlErrorKind::Syntax, line, column));
        }
        Ok(Yaml::Tagged(
            tag.suffix,
            Box::new(value),
            SourceLocation { line, column },
        ))
    }
}

fn wrap_tag(value: Yaml, tag: Option<&Tag>, location: SourceLocation) -> Yaml {
    let Some(tag) = tag else { return value };
    if tag.is_yaml_core_schema() {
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

fn resolve_plain(
    text: &str,
    builder: &Builder,
    line: usize,
    column: usize,
) -> Result<Resolved, YamlError> {
    if is_null(text) {
        return Ok(Resolved::Null);
    }
    if let Some(value) = bool_literal(text) {
        return Ok(Resolved::Bool(value));
    }
    if let Some((negative, radix, digits)) = int_literal(text) {
        return integer(negative, radix, digits)
            .map(Resolved::Int)
            .ok_or_else(|| {
                builder.error(
                    YamlErrorKind::OutOfRangeInteger(text.to_owned()),
                    line,
                    column,
                )
            });
    }
    if let Some(value) = float_literal(text) {
        return Ok(Resolved::Float(value));
    }
    Ok(Resolved::Str)
}

/// Whether the decoder resolves a plain scalar as a string.
pub(crate) fn plain_scalar_is_string(text: &str) -> bool {
    !is_null(text)
        && bool_literal(text).is_none()
        && int_literal(text).is_none()
        && float_literal(text).is_none()
}

/// Return root mapping keys without decoding nested values. This is used to
/// distinguish a stacked frontmatter block from rendered YAML body even when
/// a nested value contains a duplicate key.
pub(crate) fn root_string_keys(input: &str) -> Option<Vec<String>> {
    let mut scanner = RootKeyScanner::default();
    for event in Parser::new_from_str(input) {
        let (event, _) = event.ok()?;
        scanner.push(event)?;
    }
    scanner.finish()
}

#[derive(Default)]
struct RootKeyScanner {
    frames: Vec<RootFrame>,
    root_is_mapping: bool,
    root_started: bool,
    keys: Vec<String>,
}

impl RootKeyScanner {
    fn push(&mut self, event: Event<'_>) -> Option<()> {
        match event {
            Event::MappingStart(_, _) => self.open_mapping()?,
            Event::SequenceStart(_, _) => self.open_sequence()?,
            Event::Scalar(value, style, _, tag) => {
                self.scalar(value.into_owned(), style, tag.as_deref())?;
            }
            Event::Alias(_) => {
                if self.root_key_is_next() {
                    return None;
                }
                consume_root_node(&mut self.frames);
            }
            Event::MappingEnd | Event::SequenceEnd => {
                self.frames.pop()?;
            }
            Event::Nothing
            | Event::StreamStart
            | Event::StreamEnd
            | Event::DocumentStart(_)
            | Event::DocumentEnd => {}
        }
        Some(())
    }

    fn open_mapping(&mut self) -> Option<()> {
        if self.frames.is_empty() {
            if self.root_started {
                return None;
            }
            self.root_started = true;
            self.root_is_mapping = true;
        } else if self.root_key_is_next() {
            return None;
        }
        consume_root_node(&mut self.frames);
        self.frames.push(RootFrame::Mapping {
            expecting_key: true,
        });
        Some(())
    }

    fn open_sequence(&mut self) -> Option<()> {
        if self.frames.is_empty() {
            if self.root_started {
                return None;
            }
            self.root_started = true;
        } else if self.root_key_is_next() {
            return None;
        }
        consume_root_node(&mut self.frames);
        self.frames.push(RootFrame::Sequence);
        Some(())
    }

    fn scalar(&mut self, text: String, style: ScalarStyle, tag: Option<&Tag>) -> Option<()> {
        if self.frames.is_empty() {
            if self.root_started {
                return None;
            }
            self.root_started = true;
        } else if self.root_key_is_next() {
            let is_string = match tag {
                Some(tag) if tag.is_yaml_core_schema() => tag.suffix == "str",
                Some(_) => false,
                None if style == ScalarStyle::Plain => plain_scalar_is_string(&text),
                None => true,
            };
            if !is_string {
                return None;
            }
            self.keys.push(text);
            consume_root_node(&mut self.frames);
            return Some(());
        }
        consume_root_node(&mut self.frames);
        Some(())
    }

    fn root_key_is_next(&self) -> bool {
        self.frames.len() == 1
            && matches!(
                self.frames.last(),
                Some(RootFrame::Mapping {
                    expecting_key: true
                })
            )
    }

    fn finish(self) -> Option<Vec<String>> {
        (self.root_started && self.root_is_mapping && self.frames.is_empty()).then_some(self.keys)
    }
}

enum RootFrame {
    Mapping { expecting_key: bool },
    Sequence,
}

fn consume_root_node(frames: &mut [RootFrame]) {
    if let Some(RootFrame::Mapping { expecting_key }) = frames.last_mut() {
        *expecting_key = !*expecting_key;
    }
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
    fn tagged_empty_plain_scalar_is_frontmatter_only_error() {
        assert!(matches!(
            parse("value: !custom\n", Policy::FRONTMATTER)
                .unwrap_err()
                .kind,
            YamlErrorKind::Syntax
        ));
        parse("value: !custom\n", Policy::VAR_FILE).unwrap();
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
}
