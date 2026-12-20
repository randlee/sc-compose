//! Decode YAML mappings while retaining duplicate key identity.
use crate::messages::DUPLICATE_ENTRY_WITH;
use std::cell::{Cell, RefCell};
use std::fmt;

use serde::de::{DeserializeSeed, EnumAccess, Error, MapAccess, SeqAccess, VariantAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_yaml::{Mapping, Value};

pub(crate) struct CheckedValue(pub(crate) Value);

impl CheckedValue {
    pub(crate) fn deserialize_checked<'de, D: Deserializer<'de>>(
        deserializer: D,
        duplicate: &Cell<bool>,
        duplicate_key: &RefCell<Option<String>>,
    ) -> Result<Self, D::Error> {
        ValueSeed {
            duplicate: Some(duplicate),
            duplicate_key: Some(duplicate_key),
            keys_only: false,
            declaration: None,
        }
        .deserialize(deserializer)
    }
}

impl<'de> Deserialize<'de> for CheckedValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        ValueSeed {
            duplicate: None,
            duplicate_key: None,
            keys_only: false,
            declaration: None,
        }
        .deserialize(deserializer)
    }
}

#[derive(Clone, Copy)]
struct ValueSeed<'a> {
    duplicate: Option<&'a Cell<bool>>,
    duplicate_key: Option<&'a RefCell<Option<String>>>,
    keys_only: bool,
    declaration: Option<&'a str>,
}

pub(super) fn check_yaml(
    input: &str,
    declaration: Option<&str>,
) -> Result<(), (serde_yaml::Error, bool)> {
    let duplicate = Cell::new(false);
    ValueSeed {
        duplicate: Some(&duplicate),
        duplicate_key: None,
        keys_only: false,
        declaration,
    }
    .deserialize(serde_yaml::Deserializer::from_str(input))
    .map(|_| ())
    .map_err(|error| (error, duplicate.get()))
}

pub(super) fn header_keys(input: &str) -> Option<Mapping> {
    let CheckedValue(Value::Mapping(keys)) = (ValueSeed {
        duplicate: None,
        duplicate_key: None,
        keys_only: true,
        declaration: None,
    })
    .deserialize(serde_yaml::Deserializer::from_str(input))
    .ok()?
    else {
        return None;
    };
    Some(keys)
}

impl<'de> DeserializeSeed<'de> for ValueSeed<'_> {
    type Value = CheckedValue;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for ValueSeed<'_> {
    type Value = CheckedValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a YAML value")
    }
    fn visit_bool<E: Error>(self, v: bool) -> Result<Self::Value, E> {
        Ok(CheckedValue(Value::Bool(v)))
    }
    fn visit_i64<E: Error>(self, v: i64) -> Result<Self::Value, E> {
        Ok(CheckedValue(Value::Number(v.into())))
    }
    fn visit_u64<E: Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(CheckedValue(Value::Number(v.into())))
    }
    fn visit_f64<E: Error>(self, v: f64) -> Result<Self::Value, E> {
        Ok(CheckedValue(Value::Number(v.into())))
    }
    fn visit_str<E: Error>(self, v: &str) -> Result<Self::Value, E> {
        if self.declaration == Some(v) {
            return Err(E::custom(DECLARATION_MARK));
        }
        Ok(CheckedValue(Value::String(v.into())))
    }
    fn visit_string<E: Error>(self, v: String) -> Result<Self::Value, E> {
        Ok(CheckedValue(Value::String(v)))
    }
    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(CheckedValue(Value::Null))
    }
    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
        Ok(CheckedValue(Value::Null))
    }
    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        self.deserialize(deserializer)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut values = Vec::new();
        while let Some(CheckedValue(value)) = seq.next_element_seed(self)? {
            values.push(value);
        }
        Ok(CheckedValue(Value::Sequence(values)))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut values = Mapping::new();
        if self.keys_only {
            while let Some(key) = map.next_key()? {
                map.next_value::<serde::de::IgnoredAny>()?;
                values.insert(key, Value::Null);
            }
            return Ok(CheckedValue(Value::Mapping(values)));
        }
        while let Some(CheckedValue(key)) = map.next_key_seed(Self {
            declaration: None,
            ..self
        })? {
            if values.contains_key(&key) {
                if let Some(duplicate) = self.duplicate {
                    duplicate.set(true);
                }
                let key = key
                    .as_str()
                    .map_or_else(|| format!("{key:?}"), str::to_owned);
                if let Some(duplicate_key) = self.duplicate_key {
                    *duplicate_key.borrow_mut() = Some(key.clone());
                }
                return Err(A::Error::custom(sc_error::fill(
                    DUPLICATE_ENTRY_WITH,
                    &[&key],
                )));
            }
            let CheckedValue(value) = map.next_value_seed(Self {
                declaration: self
                    .declaration
                    .filter(|_| key.as_str() == Some("required_variables")),
                ..self
            })?;
            values.insert(key, value);
        }
        Ok(CheckedValue(Value::Mapping(values)))
    }
    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
        let (tag, variant) = data.variant::<String>()?;
        let CheckedValue(value) = variant.newtype_variant_seed(self)?;
        Ok(CheckedValue(Value::Tagged(Box::new(
            serde_yaml::value::TaggedValue {
                tag: serde_yaml::value::Tag::new(tag),
                value,
            },
        ))))
    }
}

pub(super) const DECLARATION_MARK: &str = "sc-compose declaration location";
