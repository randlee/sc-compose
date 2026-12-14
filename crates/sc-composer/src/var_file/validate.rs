use std::collections::BTreeMap;

use crate::{
    DiagnosticCode, InputValue, VariableName, input_value_from_yaml, validate_input_value,
};

use crate::ConfigError;

use super::decode::{DecodedVarKey, DecodedVarObject, DecodedVarValue};

pub(super) fn validate_var_object(
    object: DecodedVarObject,
) -> Result<BTreeMap<VariableName, InputValue>, ConfigError> {
    let mut vars = BTreeMap::new();
    for entry in object.entries {
        let key = match entry.key {
            DecodedVarKey::String(key) => key,
            DecodedVarKey::Yaml(key) => key
                .as_str()
                .ok_or_else(|| {
                    ConfigError::new(
                        DiagnosticCode::ErrConfigVarfile,
                        "var-file keys must be strings",
                    )
                })?
                .to_owned(),
        };
        let variable_name = VariableName::new(key.clone()).map_err(|error| {
            ConfigError::new(
                DiagnosticCode::ErrConfigVarfile,
                format!("invalid var-file key `{key}`: {error}"),
            )
        })?;
        let value = match entry.value {
            DecodedVarValue::Json(value) => {
                validate_input_value(&value).map_err(|error| {
                    ConfigError::new(
                        error.code(),
                        format!("invalid var-file value for `{key}`: {error}"),
                    )
                })?;
                value
            }
            DecodedVarValue::Yaml(value) => input_value_from_yaml(value).map_err(|error| {
                ConfigError::new(
                    error.code(),
                    format!("invalid var-file value for `{key}`: {error}"),
                )
            })?,
        };
        vars.insert(variable_name, value);
    }
    Ok(vars)
}
