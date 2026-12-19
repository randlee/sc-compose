use crate::messages::{INVALID_VAR_FILE, INVALID_VAR_FILE_2};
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
                crate::fill(INVALID_VAR_FILE, &[&key, &error]),
            )
        })?;
        let value = value.map_err(|error| {
            ConfigError::new(
                error.code(),
                crate::fill(INVALID_VAR_FILE_2, &[&key, &error]),
            )
        })?;
        vars.insert(variable_name, value);
    }
    Ok(vars)
}
