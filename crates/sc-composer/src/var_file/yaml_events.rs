//! The var-file YAML decoder: `saphyr-parser` events built straight into an `InputValue`.
//!
//! Scalars resolve as `yaml_serde` did (`resolve_plain`); integers go through
//! `decode::integer`, the one range rule. Anchors and aliases are expanded (bounded by
//! `MAX_NODES`), tags other than the core scalar tags are ignored, and a duplicate key or a
//! `<<` merge key is an error. Nesting is bounded by `MAX_DEPTH`.

use std::collections::HashMap;

use saphyr_parser::{Event, Parser, ScalarStyle, Span, Tag};
use serde_json::{Map, Number, Value};

use super::VarFileDecodeError;
use super::decode::integer;
use crate::messages::DUPLICATE_MAPPING_KEY;

/// The most nodes one document may expand to, aliases included.
const MAX_NODES: usize = 1_000_000;
/// The deepest collection nesting; `saphyr-parser` limits flow nesting only.
const MAX_DEPTH: usize = 128;

fn invalid(reason: impl Into<String>) -> VarFileDecodeError {
    VarFileDecodeError::InvalidFormat(reason.into())
}

fn shape(message: &str) -> VarFileDecodeError {
    VarFileDecodeError::Shape {
        error: crate::InvalidInputValueError::new(crate::codes::ERR_VAL_OBJECT_SHAPE, message),
    }
}

/// An open collection: its anchor, its items so far and the tallest child it holds.
enum Frame {
    Sequence(usize, Vec<Value>, usize),
    Mapping(usize, Map<String, Value>, Option<String>, usize),
}

impl Frame {
    fn tallest(&mut self) -> &mut usize {
        match self {
            Self::Sequence(.., height) | Self::Mapping(.., height) => height,
        }
    }
}

#[derive(Default)]
struct Builder {
    stack: Vec<Frame>,
    anchors: HashMap<usize, (Value, usize)>,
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
        builder
            .event(event, span)
            .map_err(|error| builder.locate(error, span.start.line(), span.start.col() + 1))?;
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
                self.place(value, 0, anchor)?;
            }
            Event::Alias(id) => {
                let (value, height) = self
                    .anchors
                    .get(&id)
                    .cloned()
                    .ok_or_else(|| invalid("alias to an anchor that is not complete"))?;
                // The pasted value nests under every open collection.
                if self.stack.len() + height > MAX_DEPTH {
                    return Err(VarFileDecodeError::RecursionLimit);
                }
                self.nodes += weight(&value);
                self.place(value, height, 0)?;
            }
            Event::SequenceStart(anchor, _) => self.open(Frame::Sequence(anchor, Vec::new(), 0))?,
            Event::MappingStart(anchor, _) => {
                self.open(Frame::Mapping(anchor, Map::new(), None, 0))?;
            }
            Event::SequenceEnd | Event::MappingEnd => {
                let (anchor, value, height) = match self.stack.pop() {
                    Some(Frame::Sequence(anchor, items, height)) => {
                        (anchor, Value::Array(items), height)
                    }
                    Some(Frame::Mapping(anchor, map, _, height)) => {
                        (anchor, Value::Object(map), height)
                    }
                    None => return Err(invalid("unbalanced collection")),
                };
                self.place(value, height + 1, anchor)?;
            }
            Event::Nothing | Event::StreamStart | Event::StreamEnd | Event::DocumentEnd => {}
        }
        Ok(())
    }

    /// Names where any decode error happened, from the frames being built (`a.b[1]`), and its line and column.
    fn locate(&self, error: VarFileDecodeError, line: usize, column: usize) -> VarFileDecodeError {
        let mut path = String::new();
        for frame in &self.stack {
            match frame {
                Frame::Sequence(_, items, _) => path.extend(["[", &items.len().to_string(), "]"]),
                Frame::Mapping(_, _, Some(key), _) => {
                    // A key that could be read as nesting is quoted: `v["a.b"].c`, `v[""].c`.
                    let plain = !key.is_empty() && !key.contains(['.', '[', ']', '"']);
                    match (plain, path.is_empty()) {
                        (true, true) => path.push_str(key),
                        (true, false) => path.extend([".", key.as_str()]),
                        (false, _) => path.extend([
                            "[",
                            &serde_json::Value::from(key.as_str()).to_string(),
                            "]",
                        ]),
                    }
                }
                Frame::Mapping(..) => {}
            }
        }
        VarFileDecodeError::At {
            path,
            line,
            column,
            error: Box::new(error),
        }
    }

    fn open(&mut self, frame: Frame) -> Result<(), VarFileDecodeError> {
        if self.stack.len() >= MAX_DEPTH {
            return Err(VarFileDecodeError::RecursionLimit);
        }
        self.stack.push(frame);
        Ok(())
    }

    fn at_key(&self) -> bool {
        matches!(self.stack.last(), Some(Frame::Mapping(_, _, None, _)))
    }

    /// `height` is the value's own nesting: 0 for a scalar, else 1 plus its tallest child.
    fn place(
        &mut self,
        value: Value,
        height: usize,
        anchor: usize,
    ) -> Result<(), VarFileDecodeError> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(invalid("repetition limit exceeded"));
        }
        if anchor != 0 {
            self.anchors.insert(anchor, (value.clone(), height));
        }
        if let Some(frame) = self.stack.last_mut() {
            let tallest = frame.tallest();
            *tallest = (*tallest).max(height);
        }
        match self.stack.last_mut() {
            Some(Frame::Sequence(_, items, _)) => items.push(value),
            Some(Frame::Mapping(_, map, key @ None, _)) => match value {
                Value::String(text) => {
                    // Checked at the key, so the error is located at the key and names it.
                    let repeated = map.contains_key(&text);
                    let name = text.clone();
                    *key = Some(text);
                    if repeated {
                        return Err(invalid(sc_error::fill(DUPLICATE_MAPPING_KEY, &[&name])));
                    }
                }
                _ => return Err(shape("expected object/map keys to be strings")),
            },
            Some(Frame::Mapping(_, map, key, _)) => {
                map.insert(key.take().unwrap_or_default(), value);
            }
            None => self.root = Some(value),
        }
        Ok(())
    }
}

fn weight(value: &Value) -> usize {
    1 + match value {
        Value::Array(items) => items.iter().map(weight).sum(),
        Value::Object(map) => map.values().map(|v| 1 + weight(v)).sum(),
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
        Some("float") => {
            return float_literal(text)
                .ok_or_else(|| invalid("scalar does not match its tag"))
                .and_then(float);
        }
        Some("null") => (!text.is_empty() && is_null(text)).then_some(Value::Null),
        None if style == ScalarStyle::Plain => return resolve_plain(text),
        _ => return Ok(Value::String(text.to_owned())),
    };
    resolved.ok_or_else(|| invalid("scalar does not match its tag"))
}

/// A float as a JSON number; `.inf` and `.nan` have none.
fn float(value: f64) -> Result<Value, VarFileDecodeError> {
    Number::from_f64(value)
        .map(Value::Number)
        .ok_or_else(|| shape("expected a JSON-compatible number"))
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

/// The resolution of a plain scalar.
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
    float_literal(text).map_or_else(|| Ok(Value::String(text.to_owned())), float)
}

/// An integer literal as `(negative, radix, digits)`: an optional sign, then `0x`/`0o`/`0b`
/// digits or decimal digits without a leading zero.
pub(super) fn int_literal(text: &str) -> Option<(bool, u32, &str)> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// What the retired `yaml_serde` path produced: its value converted by
    /// `input_value_from_yaml`, which drops tags.
    fn old(text: &str) -> Option<Value> {
        let value = serde_yaml::from_str::<serde_yaml::Value>(text).ok()?;
        crate::input_value_from_yaml(value).ok()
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
            match (old(text), parse(text)) {
                (Some(old), Ok(new)) if old == new => compared += 1,
                (_, Err(VarFileDecodeError::OutOfRangeInteger { value })) => {
                    let (negative, radix, digits) =
                        int_literal(&value).expect("an integer literal");
                    let fits = u128::from_str_radix(digits, radix).is_ok_and(|m| {
                        if negative {
                            m <= i64::MIN.unsigned_abs().into()
                        } else {
                            u64::try_from(m).is_ok()
                        }
                    });
                    assert!(!fits, "{value} fits in i64..=u64: {text:?}");
                }
                (_, Err(VarFileDecodeError::UnsupportedYamlMergeKey { .. })) => {
                    assert!(text.contains("<<"), "{text:?}");
                }
                (None, Err(_)) => compared += 1,
                (old, new) => differences.push(format!("{text:?}\n  old: {old:?}\n  new: {new:?}")),
            }
        }
        assert!(compared > 0);
        assert!(differences.is_empty(), "{}", differences.join("\n"));
    }
}
