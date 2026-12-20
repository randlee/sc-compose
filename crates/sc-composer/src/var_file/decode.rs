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
    let value = serde_yaml::from_str::<serde_yaml::Value>(contents)
        .map_err(VarFileDecodeError::InvalidFormat)?;
    if let Some((line, column)) = yaml::find_yaml_merge_key(contents) {
        return Err(VarFileDecodeError::UnsupportedYamlMergeKey { line, column });
    }
    Ok(DecodedInput::Yaml(value))
}
