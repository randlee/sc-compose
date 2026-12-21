use serde::Deserialize;

use crate::frontmatter::duplicates::CheckedValue;

use super::VarFileDecodeError;
use super::decode::DecodedVarObject;

pub(super) fn decode_json_object(
    value: serde_json::Value,
) -> Result<DecodedVarObject, VarFileDecodeError> {
    let serde_json::Value::Object(object) = value else {
        return Err(VarFileDecodeError::NotAnObject);
    };
    Ok(object
        .into_iter()
        .map(|(key, value)| (Ok(key), Ok(value)))
        .collect())
}

pub(super) fn parse_json_value_rejecting_duplicate_keys(
    contents: &str,
) -> Result<serde_json::Value, serde_json::Error> {
    let mut deserializer = serde_json::Deserializer::from_str(contents);
    let CheckedValue(value) = CheckedValue::deserialize(&mut deserializer)?;
    deserializer.end()?;
    serde_json::to_value(value)
}
