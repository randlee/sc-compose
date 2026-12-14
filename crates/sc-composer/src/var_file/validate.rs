use std::collections::BTreeMap;

use crate::{DiagnosticCode, InputValue, VariableName};

use crate::ConfigError;

use super::decode::DecodedVarObject;

pub(super) fn validate_var_object(
    object: DecodedVarObject,
) -> Result<BTreeMap<VariableName, InputValue>, ConfigError> {
    let mut vars = BTreeMap::new();
    for (key, value) in object {
        let key = key?;
        let variable_name = VariableName::new(key.clone()).map_err(|error| {
            ConfigError::new(
                DiagnosticCode::ErrConfigVarfile,
                format!("invalid var-file key `{key}`: {error}"),
            )
        })?;
        let value = value.map_err(|error| {
            ConfigError::new(
                error.code(),
                format!("invalid var-file value for `{key}`: {error}"),
            )
        })?;
        vars.insert(variable_name, value);
    }
    Ok(vars)
}
