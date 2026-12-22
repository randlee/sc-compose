use crate::messages::INVALID_VAR_FILE;
use std::collections::BTreeMap;

use crate::{ComposeError, InputValue, VariableName};

use super::decode::DecodedVarObject;

pub(super) fn validate_var_object(
    object: DecodedVarObject,
) -> Result<BTreeMap<VariableName, InputValue>, ComposeError> {
    let mut vars = BTreeMap::new();
    for (key, value) in object {
        let variable_name = VariableName::new(key.clone()).map_err(|error| {
            crate::codes::err_config_varfile(sc_error::fill(INVALID_VAR_FILE, &[&key, &error]))
        })?;
        vars.insert(variable_name, value);
    }
    Ok(vars)
}
