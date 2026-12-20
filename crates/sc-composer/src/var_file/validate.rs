use crate::messages::{INVALID_VAR_FILE, INVALID_VAR_FILE_2};
use std::collections::BTreeMap;

use crate::{ComposeError, InputValue, VariableName};

use super::decode::DecodedVarObject;

pub(super) fn validate_var_object(
    object: DecodedVarObject,
) -> Result<BTreeMap<VariableName, InputValue>, ComposeError> {
    let mut vars = BTreeMap::new();
    for (key, value) in object {
        let key = key?;
        let variable_name = VariableName::new(key.clone()).map_err(|error| {
            crate::codes::err_config_varfile(sc_error::fill(INVALID_VAR_FILE, &[&key, &error]))
        })?;
        let value = value.map_err(|error| {
            let message = sc_error::fill(INVALID_VAR_FILE_2, &[&key, &error]);
            sc_error::Error::from_code(error.code(), &message)
                .with_message(&message)
                .with_class(crate::codes::CONFIG)
        })?;
        vars.insert(variable_name, value);
    }
    Ok(vars)
}

#[cfg(test)]
mod tests {
    #[test]
    fn invalid_object_shape_keeps_config_class_on_var_file_path() {
        let object = vec![(
            Ok("value".to_owned()),
            Err(crate::InvalidInputValueError::new(
                crate::codes::ERR_VAL_OBJECT_SHAPE,
                "expected object/map keys to be strings",
            )),
        )];
        let error = super::validate_var_object(object).unwrap_err();
        assert_eq!(error.code(), Some(crate::codes::ERR_VAL_OBJECT_SHAPE));
        assert_eq!(error.class(), crate::codes::CONFIG);
        assert!(
            error
                .message()
                .contains("expected object/map keys to be strings")
        );
    }
}
