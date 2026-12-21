use super::VarFileDecodeError;
use super::decode::DecodedVarObject;

pub(super) fn decode_json_object(
    value: serde_json::Value,
) -> Result<DecodedVarObject, VarFileDecodeError> {
    let serde_json::Value::Object(object) = value else {
        return Err(VarFileDecodeError::NotAnObject);
    };
    Ok(object.into_iter().collect())
}
