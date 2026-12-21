//! Strict JSON parsing with duplicate-key rejection.

use std::fmt;

use serde::de::{DeserializeSeed, Error as _, MapAccess, SeqAccess, Visitor};
use serde::{Deserializer, de};

const DUPLICATE_KEY_PREFIX: &str = "sc-composer duplicate JSON key:";

#[derive(Debug)]
pub(crate) enum StrictJsonError {
    DuplicateKey {
        key: String,
        source: serde_json::Error,
    },
    TrailingData,
    Syntax(serde_json::Error),
}

/// Parse one JSON value, rejecting duplicate keys in every object.
pub(crate) fn parse(source: &str) -> Result<serde_json::Value, StrictJsonError> {
    let mut scan = serde_json::Deserializer::from_str(source);
    if let Err(error) = TokenWalk.deserialize(&mut scan) {
        if let Some(key) = duplicate_key(&error) {
            return Err(StrictJsonError::DuplicateKey { key, source: error });
        }
        return Err(StrictJsonError::Syntax(error));
    }
    scan.end().map_err(|_error| StrictJsonError::TrailingData)?;
    serde_json::from_str(source).map_err(StrictJsonError::Syntax)
}

fn duplicate_key(error: &serde_json::Error) -> Option<String> {
    let encoded = error.to_string();
    let encoded = encoded.strip_prefix(DUPLICATE_KEY_PREFIX)?;
    let (length, text) = encoded.split_once(':')?;
    let length = length.parse::<usize>().ok()?;
    text.get(..length).map(str::to_owned)
}

#[derive(Clone, Copy)]
struct TokenWalk;

impl<'de> DeserializeSeed<'de> for TokenWalk {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for TokenWalk {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E: de::Error>(self, _value: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E: de::Error>(self, _value: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E: de::Error>(self, _value: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E: de::Error>(self, _value: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E: de::Error>(self, _value: &str) -> Result<(), E> {
        Ok(())
    }

    fn visit_string<E: de::Error>(self, _value: String) -> Result<(), E> {
        Ok(())
    }

    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_none<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        self.deserialize(deserializer)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while seq.next_element_seed(self)?.is_some() {}
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut keys = std::collections::HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key.clone()) {
                return Err(A::Error::custom(format!(
                    "{DUPLICATE_KEY_PREFIX}{}:{key}",
                    key.len()
                )));
            }
            map.next_value_seed(self)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{StrictJsonError, parse};

    #[test]
    fn rejects_duplicate_keys_at_nested_depth() {
        let error = parse(r#"{"outer":{"name":1,"name":2}}"#).unwrap_err();
        assert!(matches!(error, StrictJsonError::DuplicateKey { key, .. } if key == "name"));
    }

    #[test]
    fn separates_trailing_data_from_syntax_errors() {
        assert!(matches!(parse("{} {}"), Err(StrictJsonError::TrailingData)));
        assert!(matches!(parse("{\"x\":"), Err(StrictJsonError::Syntax(_))));
    }

    #[test]
    fn duplicate_key_error_keeps_non_ascii_and_delimiter_text() {
        let error = parse(r#"{"a at line 2: 🪡":1,"a at line 2: 🪡":2}"#).unwrap_err();
        assert!(
            matches!(error, StrictJsonError::DuplicateKey { key, .. } if key == "a at line 2: 🪡")
        );
    }
}
