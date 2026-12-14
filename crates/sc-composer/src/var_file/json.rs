use serde::Deserialize;

use crate::frontmatter::duplicates::CheckedValue;

use super::VarFileDecodeError;
use super::decode::{DecodedVarEntry, DecodedVarKey, DecodedVarObject, DecodedVarValue};

pub(super) fn find_out_of_range_json_integer(contents: &str) -> Option<String> {
    let bytes = contents.as_bytes();
    let mut index = 0;
    let mut in_string = false;
    let mut escaped = false;

    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        if byte == b'"' {
            in_string = true;
            index += 1;
            continue;
        }
        if byte != b'-' && !byte.is_ascii_digit() {
            index += 1;
            continue;
        }

        let start = index;
        index += 1;
        while index < bytes.len()
            && !matches!(
                bytes[index],
                b' ' | b'\t' | b'\r' | b'\n' | b',' | b']' | b'}'
            )
        {
            index += 1;
        }
        let token = &contents[start..index];
        if token.contains('.') || token.contains('e') || token.contains('E') {
            continue;
        }

        if token.starts_with('-') {
            match token.parse::<i128>() {
                Ok(value) if value >= i128::from(i64::MIN) => {}
                _ => return Some(token.to_owned()),
            }
        } else {
            match token.parse::<u128>() {
                Ok(value) if value <= u128::from(u64::MAX) => {}
                _ => return Some(token.to_owned()),
            }
        }
    }
    None
}

pub(super) fn decode_json_object(
    value: serde_json::Value,
) -> Result<DecodedVarObject, VarFileDecodeError> {
    let serde_json::Value::Object(object) = value else {
        return Err(VarFileDecodeError::NotAnObject);
    };
    Ok(DecodedVarObject {
        entries: object
            .into_iter()
            .map(|(key, value)| DecodedVarEntry {
                key: DecodedVarKey::String(key),
                value: DecodedVarValue::Json(value),
            })
            .collect(),
    })
}

pub(super) fn parse_json_value_rejecting_duplicate_keys(
    contents: &str,
) -> Result<serde_json::Value, serde_json::Error> {
    let mut deserializer = serde_json::Deserializer::from_str(contents);
    let CheckedValue(value) = CheckedValue::deserialize(&mut deserializer)?;
    deserializer.end()?;
    serde_json::to_value(value)
}
