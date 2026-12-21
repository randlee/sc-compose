//! Dependency-free structured error data and JSON writing.

use std::{any::Any, borrow::Cow, fmt::Write, path::Path};

/// A finite floating-point value that JSON can represent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finite(f64);

impl Finite {
    /// Accepts a finite value, rejecting NaN and both infinities.
    #[must_use]
    pub fn new(value: f64) -> Option<Self> {
        value.is_finite().then_some(Self(value))
    }
    /// Returns the finite value.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

/// A lossless structured detail value; object keys may be static or owned.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    /// An explicitly absent value.
    Null,
    /// Unicode text.
    Text(String),
    /// Signed integer.
    Int(i64),
    /// Unsigned integer, including values above the signed range.
    UInt(u64),
    /// Finite floating-point number, written in shortest round-trip form.
    Float(Finite),
    /// Boolean.
    Bool(bool),
    /// Ordered values.
    List(Vec<Field>),
    /// Ordered key/value pairs, including runtime map keys.
    Object(Vec<(Cow<'static, str>, Field)>),
}

/// A typed payload that also exposes its complete wire representation.
pub trait Detail: Any + Send + Sync {
    /// Returns the payload's key and structured value.
    fn field(&self) -> (&'static str, Field);
}

impl Field {
    /// Serializes this value as JSON, retaining object and list order.
    #[must_use]
    pub fn to_json(&self) -> String {
        match self {
            Self::Null => "null".into(),
            Self::Text(text) => quote(text),
            Self::Int(value) => value.to_string(),
            Self::UInt(value) => value.to_string(),
            Self::Float(value) => format!("{:?}", value.get()),
            Self::Bool(value) => value.to_string(),
            Self::List(values) => format!(
                "[{}]",
                values
                    .iter()
                    .map(Self::to_json)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            Self::Object(values) => format!(
                "{{{}}}",
                values
                    .iter()
                    .map(|(key, value)| format!("{}:{}", quote(key), value.to_json()))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        }
    }
}

pub(crate) fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch <= '\u{1f}' => {
                let _ = write!(out, "\\u{:04x}", u32::from(ch));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

impl From<&str> for Field {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}
impl From<String> for Field {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}
impl From<i64> for Field {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}
impl From<usize> for Field {
    fn from(value: usize) -> Self {
        Self::Int(i64::try_from(value).unwrap_or(i64::MAX))
    }
}
impl From<bool> for Field {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}
impl From<&Path> for Field {
    fn from(value: &Path) -> Self {
        Self::Text(value.to_string_lossy().into_owned())
    }
}
impl<T: Into<Field>> From<Vec<T>> for Field {
    fn from(value: Vec<T>) -> Self {
        Self::List(value.into_iter().map(Into::into).collect())
    }
}
impl<T: Into<Field>> From<Option<T>> for Field {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}
