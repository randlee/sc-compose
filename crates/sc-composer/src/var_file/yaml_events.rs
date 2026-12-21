//! The var-file YAML decoder: `saphyr-parser` events built into a value.
//!
//! Scalars resolve by the YAML 1.2 core schema (`resolve_plain`); integers go through
//! `decode::integer`, the one range rule. Anchors and aliases are expanded (bounded by
//! `MAX_NODES`), tags other than the core scalar tags are ignored, and a duplicate key or a
//! `<<` merge key is an error.

use std::collections::HashMap;

use saphyr_parser::{Event, Parser, ScalarStyle, Span, Tag};
use serde_yaml::{Mapping, Number, Value};

use super::VarFileDecodeError;
use super::decode::{DecodedVarObject, integer};

/// The most nodes one document may expand to, aliases included.
const MAX_NODES: usize = 1_000_000;

/// A document the YAML grammar rejects, with the parser's reason.
#[derive(Debug)]
pub(super) struct YamlError(String);

impl std::fmt::Display for YamlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for YamlError {}

fn invalid(reason: impl Into<String>) -> VarFileDecodeError {
    VarFileDecodeError::InvalidFormat(YamlError(reason.into()))
}

enum Frame {
    Sequence(usize, Vec<Value>),
    Mapping(usize, Mapping, Option<Value>),
}

#[derive(Default)]
struct Builder {
    stack: Vec<Frame>,
    anchors: HashMap<usize, Value>,
    root: Option<Value>,
    documents: usize,
    nodes: usize,
    merge_key: Option<(usize, usize)>,
}

/// Parses one YAML document (none is `null`) into a value.
pub(super) fn parse(contents: &str) -> Result<Value, VarFileDecodeError> {
    let mut builder = Builder::default();
    for event in Parser::new_from_str(contents) {
        let (event, span) = event.map_err(|error| invalid(error.to_string()))?;
        builder.event(event, span)?;
    }
    match builder.merge_key {
        Some((line, column)) => Err(VarFileDecodeError::UnsupportedYamlMergeKey { line, column }),
        None => Ok(builder.root.unwrap_or(Value::Null)),
    }
}

impl Builder {
    fn event(&mut self, event: Event<'_>, span: Span) -> Result<(), VarFileDecodeError> {
        match event {
            Event::DocumentStart(_) => {
                self.documents += 1;
                if self.documents > 1 {
                    return Err(invalid("more than one YAML document"));
                }
            }
            Event::Scalar(text, style, anchor, tag) => {
                if self.at_key() && style == ScalarStyle::Plain && text == "<<" {
                    // Reported after the whole document parsed: a syntax error comes first.
                    self.merge_key
                        .get_or_insert((span.start.line(), span.start.col() + 1));
                }
                let value = scalar(&text, style, tag.as_deref())?;
                self.place(value, anchor)?;
            }
            Event::Alias(id) => {
                let value = self
                    .anchors
                    .get(&id)
                    .cloned()
                    .ok_or_else(|| invalid("alias to an anchor that is not complete"))?;
                self.nodes += weight(&value);
                self.place(value, 0)?;
            }
            Event::SequenceStart(anchor, _) => self.stack.push(Frame::Sequence(anchor, Vec::new())),
            Event::MappingStart(anchor, _) => {
                self.stack
                    .push(Frame::Mapping(anchor, Mapping::new(), None));
            }
            Event::SequenceEnd | Event::MappingEnd => {
                let (anchor, value) = match self.stack.pop() {
                    Some(Frame::Sequence(anchor, items)) => (anchor, Value::Sequence(items)),
                    Some(Frame::Mapping(anchor, map, _)) => (anchor, Value::Mapping(map)),
                    None => return Err(invalid("unbalanced collection")),
                };
                self.place(value, anchor)?;
            }
            Event::Nothing | Event::StreamStart | Event::StreamEnd | Event::DocumentEnd => {}
        }
        Ok(())
    }

    fn at_key(&self) -> bool {
        matches!(self.stack.last(), Some(Frame::Mapping(_, _, None)))
    }

    fn place(&mut self, value: Value, anchor: usize) -> Result<(), VarFileDecodeError> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(invalid("repetition limit exceeded"));
        }
        if anchor != 0 {
            self.anchors.insert(anchor, value.clone());
        }
        match self.stack.last_mut() {
            Some(Frame::Sequence(_, items)) => items.push(value),
            Some(Frame::Mapping(_, _, key @ None)) => *key = Some(value),
            Some(Frame::Mapping(_, map, key)) => {
                let key = key.take().unwrap_or(Value::Null);
                if map.insert(key, value).is_some() {
                    return Err(invalid("duplicate mapping key"));
                }
            }
            None => self.root = Some(value),
        }
        Ok(())
    }
}

fn weight(value: &Value) -> usize {
    1 + match value {
        Value::Sequence(items) => items.iter().map(weight).sum(),
        Value::Mapping(map) => map.iter().map(|(k, v)| weight(k) + weight(v)).sum(),
        _ => 0,
    }
}

/// A scalar event: a core tag forces its type, otherwise only a plain scalar is resolved.
fn scalar(text: &str, style: ScalarStyle, tag: Option<&Tag>) -> Result<Value, VarFileDecodeError> {
    let forced = tag
        .filter(|tag| tag.is_yaml_core_schema())
        .map(|tag| tag.suffix.as_str());
    let resolved = match forced {
        Some("bool") => bool_literal(text).map(Value::Bool),
        Some("int") => int_literal(text)
            .map(|(n, r, d)| integer(text, n, r, d).map(Value::Number))
            .transpose()?,
        Some("float") => float_literal(text).map(|f| Value::Number(Number::from(f))),
        Some("null") => (!text.is_empty() && is_null(text)).then_some(Value::Null),
        None if style == ScalarStyle::Plain => return resolve_plain(text),
        _ => return Ok(Value::String(text.to_owned())),
    };
    resolved.ok_or_else(|| invalid("scalar does not match its tag"))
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

/// The core-schema resolution of a plain scalar.
fn resolve_plain(text: &str) -> Result<Value, VarFileDecodeError> {
    if is_null(text) {
        return Ok(Value::Null);
    }
    if let Some(boolean) = bool_literal(text) {
        return Ok(Value::Bool(boolean));
    }
    if let Some((negative, radix, digits)) = int_literal(text) {
        return integer(text, negative, radix, digits).map(Value::Number);
    }
    Ok(float_literal(text).map_or_else(
        || Value::String(text.to_owned()),
        |float| Value::Number(Number::from(float)),
    ))
}

/// An integer literal as `(negative, radix, digits)`: an optional sign, then `0x`/`0o`/`0b`
/// digits or decimal digits without a leading zero.
fn int_literal(text: &str) -> Option<(bool, u32, &str)> {
    let (negative, rest) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = rest.strip_prefix(prefix) {
            let valid = !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix));
            return valid.then_some((negative, radix, digits));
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
                        .filter(|float| float.is_finite())
                })
                .flatten()
        }
    }
}

pub(super) fn decode_yaml_object(value: Value) -> Result<DecodedVarObject, VarFileDecodeError> {
    let Value::Mapping(object) = value else {
        return Err(VarFileDecodeError::NotAnObject);
    };
    Ok(object
        .into_iter()
        .map(|(key, value)| {
            (
                key.as_str().map(str::to_owned).ok_or_else(|| {
                    crate::codes::err_config_varfile("var-file keys must be strings")
                }),
                crate::input_value_from_yaml(value),
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the retired `yaml_serde` path produced, as `input_value_from_yaml` sees it: tags
    /// dropped.
    fn old(text: &str) -> Result<Value, serde_yaml::Error> {
        fn untagged(value: Value) -> Value {
            match value {
                Value::Tagged(tagged) => untagged(tagged.value),
                Value::Sequence(items) => {
                    Value::Sequence(items.into_iter().map(untagged).collect())
                }
                Value::Mapping(map) => Value::Mapping(
                    map.into_iter()
                        .map(|(key, value)| (untagged(key), untagged(value)))
                        .collect(),
                ),
                other => other,
            }
        }
        serde_yaml::from_str::<Value>(text).map(untagged)
    }

    fn fixture_texts() -> Vec<String> {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path
                    .extension()
                    .is_some_and(|ext| matches!(ext.to_str(), Some("yaml" | "yml" | "json")))
                {
                    out.extend(std::fs::read_to_string(&path));
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut out = Vec::new();
        for dir in ["tests", "crates", "bindings", "docs", "examples"] {
            walk(&root.join(dir), &mut out);
        }
        out
    }

    const CORPUS: &[&str] = &[
        "",
        "~",
        "null: Null",
        "a: NULL",
        "a:",
        "a: true\nb: False\nc: TRUE\nd: yes\ne: on\nf: tRue",
        "a: 0\nb: -0\nc: +5\nd: 007\ne: -007\nf: 0x1F\ng: 0o17\nh: 0b101\ni: -0x10\nj: +0x10\nk: 0x\nl: 0xZ\nm: 1_000\nn: 0x+1",
        "a: 1.5\nb: .5\nc: 5.\nd: 1e5\ne: -1E-3\nf: +1.5\ng: .inf\nh: -.inf\ni: .NaN\nj: +.inf\nk: inf\nl: nan\nm: 1e999\nn: 00.5\no: 0.5\np: -.NAN\nq: +-1",
        "a: 18446744073709551615\nb: -9223372036854775808\nc: 9223372036854775807\nd: 9223372036854775808",
        "a: '12'\nb: \"true\"\nc: !!str 12\nd: !!int '12'\ne: !!float 1\nf: !!bool true\ng: !!null ''\nh: !foo 12\ni: !foo \"12\"\nj: !!binary abc\nk: !!str\nl: !!int 0x1F",
        "a: &x [1, 2]\nb: *x\nc: &y {k: v}\nd: *y\ne: &s text\nf: *s",
        "a: |\n  line\n  two\nb: >\n  fold\n  ed\nc: |-\n  x\nd: >+\n  y\n\n",
        "a: 'it''s'\nb: \"tab\\tuni\\u00e9\\x41\"\nc: plain text # comment\nd: \"multi\n  line\"",
        "? [1, 2]\n: v\n? {a: b}\n: w\n1: int key\ntrue: bool key\nnull: null key\n",
        "- 1\n- [2, 3]\n- {a: 1}\n- ~\n-\n",
        "{a: 1, b: [x, y], c: {d: e}}",
        "{\"a\": 1, \"b\": [true, null, \"s\"]}",
        "\t{\"a\":\t1}",
        "{\"a\":\"\\ud83d\\ude00\"}",
        "\u{feff}a: 1\n",
        "a: 1\na: 2\n",
        "{\"a\": 1, \"a\": 2}",
        "a: 1\n---\nb: 2\n",
        "---\na: 1\n...\n",
        "--- a\n",
        "a: b: c",
        "a: [1, 2",
        "%YAML 1.2\n---\na: 1\n",
        "a: !!map {b: 1}\nc: !!seq [1]\nd: !!set {x}\n",
        "a: &a [*a]",
        "a: *undefined",
        "x: .inf\ny: 12e03\nz: 0e0\nw: 1.\nv: -.5\nu: 0.\n",
        "k: 0b2\nl: 0o8\nm: 0X1F\nn: -0b11\no: +0b11\n",
    ];

    #[test]
    fn decoder_matches_the_retired_yaml_serde_path_except_for_big_integers_and_merge_keys() {
        let mut texts: Vec<String> = CORPUS.iter().map(|text| (*text).to_owned()).collect();
        texts.extend(fixture_texts());
        assert!(texts.len() > CORPUS.len(), "no fixture files were found");
        let mut compared = 0;
        let mut differences = Vec::new();
        for text in &texts {
            // Valid JSON never reaches this decoder: `decode_input` takes it first.
            if serde_json::from_str::<serde::de::IgnoredAny>(text).is_ok() {
                continue;
            }
            let new = parse(text);
            match (old(text), new) {
                (Ok(old), Ok(new)) if old == new => compared += 1,
                (
                    Ok(_),
                    Err(
                        VarFileDecodeError::OutOfRangeInteger { .. }
                        | VarFileDecodeError::UnsupportedYamlMergeKey { .. },
                    ),
                ) => {}
                (Err(_), Err(_)) => compared += 1,
                (old, new) => differences.push(format!("{text:?}\n  old: {old:?}\n  new: {new:?}")),
            }
        }
        assert!(compared > 0);
        assert!(differences.is_empty(), "{}", differences.join("\n"));
    }
}
