use super::{VarFileDecodeError, json, yaml};

pub(super) type DecodedVarObject = Vec<(
    Result<String, crate::ComposeError>,
    Result<crate::InputValue, crate::InvalidInputValueError>,
)>;

pub(super) enum DecodedInput {
    Json(serde_json::Value),
    Yaml(serde_yaml::Value),
}

pub(super) fn decode_var_file(contents: &str) -> Result<DecodedVarObject, VarFileDecodeError> {
    match decode_input(contents)? {
        DecodedInput::Json(value) => json::decode_json_object(value),
        DecodedInput::Yaml(value) => yaml::decode_yaml_object(value),
    }
}

pub(super) fn decode_input(contents: &str) -> Result<DecodedInput, VarFileDecodeError> {
    if let Ok(value) = json::parse_json_value_rejecting_duplicate_keys(contents) {
        if let Some(value) = json::find_out_of_range_json_integer(contents) {
            return Err(VarFileDecodeError::OutOfRangeInteger { value });
        }
        return Ok(DecodedInput::Json(value));
    }
    let value = serde_yaml::from_str::<serde_yaml::Value>(contents).map_err(|error| {
        match out_of_range_literal_at(contents, &error) {
            Some(value) => VarFileDecodeError::OutOfRangeInteger { value },
            None => VarFileDecodeError::InvalidFormat(error),
        }
    })?;
    if let Some((line, column)) = yaml::find_yaml_merge_key(contents) {
        return Err(VarFileDecodeError::UnsupportedYamlMergeKey { line, column });
    }
    Ok(DecodedInput::Yaml(value))
}

/// The plain integer literal a YAML error points at, when it lies outside `i64..=u64`.
fn out_of_range_literal_at(contents: &str, error: &serde_yaml::Error) -> Option<String> {
    let index = error.location()?.index();
    let mut rest = contents.get(index..)?;
    if let Some(anchored) = rest.strip_prefix('&') {
        // The error points at the anchor; the literal follows it.
        rest = anchored.split_once(char::is_whitespace)?.1.trim_start();
    }
    let end = rest
        .find(|c: char| c.is_whitespace() || matches!(c, ',' | ']' | '}' | '#' | ':'))
        .unwrap_or(rest.len());
    let literal = &rest[..end];
    let digits = literal.strip_prefix(['-', '+']).unwrap_or(literal);
    let plain = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
    (plain && literal.parse::<i64>().is_err() && literal.parse::<u64>().is_err())
        .then(|| literal.to_owned())
}
