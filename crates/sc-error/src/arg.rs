//! One placeholder value: a scalar kept as itself, or owned text.

use crate::{Field, Finite};
use core::fmt::{self, Display};

/// One value bound to a row placeholder.
///
/// Numbers, booleans, `&'static str` and [`Ulid`] are stored as themselves and
/// need no allocation; anything else is rendered to text by [`Arg::display`].
///
/// A value made with `From` also appears in the error's details, under the
/// placeholder's name. One made with [`Arg::display`] appears in the message
/// and hint only.
#[derive(Clone, Debug)]
pub struct Arg(pub(crate) Value);

/// The stored value; not public API.
#[derive(Clone, Debug)]
#[allow(missing_docs, reason = "not public API")]
pub enum Value {
    Int(i64),
    UInt(u64),
    Float(f64),
    Bool(bool),
    Static(&'static str),
    Ulid(Ulid),
    Text(Box<str>),
}

impl Arg {
    /// Renders any displayable value to owned text, now; it is not a detail.
    #[must_use]
    pub fn display(value: impl Display) -> Self {
        Self(Value::Text(value.to_string().into()))
    }

    /// The structured value; `None` for owned text, which stays in the message only.
    pub(crate) fn field(&self) -> Option<Field> {
        Some(match self.0 {
            Value::Int(value) => Field::Int(value),
            Value::UInt(value) => Field::UInt(value),
            Value::Float(value) => {
                Finite::new(value).map_or_else(|| value.to_string().into(), Field::Float)
            }
            Value::Bool(value) => Field::Bool(value),
            Value::Static(value) => value.into(),
            Value::Ulid(value) => value.to_string().into(),
            Value::Text(_) => return None,
        })
    }
}

impl Display for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Value::Int(value) => value.fmt(f),
            Value::UInt(value) => value.fmt(f),
            Value::Float(value) => value.fmt(f),
            Value::Bool(value) => value.fmt(f),
            Value::Static(value) => f.write_str(value),
            Value::Ulid(value) => value.fmt(f),
            Value::Text(value) => f.write_str(value),
        }
    }
}

macro_rules! typed {
    ($($ty:ty => |$value:ident| $made:expr),* $(,)?) => {$(
        impl From<$ty> for Arg {
            fn from($value: $ty) -> Self {
                Self($made)
            }
        }
    )*};
}
typed!(
    i32 => |value| Value::Int(value.into()),
    i64 => |value| Value::Int(value),
    u32 => |value| Value::UInt(value.into()),
    u64 => |value| Value::UInt(value),
    usize => |value| Value::UInt(value as u64),
    f64 => |value| Value::Float(value),
    bool => |value| Value::Bool(value),
    &'static str => |value| Value::Static(value),
    Ulid => |value| Value::Ulid(value),
);

/// A ULID supplied by the caller, shown as its 26 characters.
///
/// It lets an error that is raised where allocating is not allowed carry a
/// unique, time-ordered stamp. This crate has no clock and no random source and
/// never creates one.
///
/// ```
/// let stamp = sc_error::Ulid::from(0x0156_3E3A_B5D3_D676_4C61_EFB9_9302_BD5B);
/// assert_eq!(stamp.to_string(), "01ARZ3NDEKTSV4RRFFQ69G5FAV");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ulid([u8; 16]);
impl From<u128> for Ulid {
    fn from(value: u128) -> Self {
        Self(value.to_be_bytes())
    }
}
impl Display for Ulid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = u128::from_be_bytes(self.0);
        (0..26).rev().try_for_each(|at| {
            let digit = (value >> (at * 5)) as usize & 31;
            f.write_str(&"0123456789ABCDEFGHJKMNPQRSTVWXYZ"[digit..=digit])
        })
    }
}
