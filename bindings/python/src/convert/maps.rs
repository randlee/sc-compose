use std::collections::BTreeMap;

use pyo3::prelude::*;
use sc_composer::{InputValue, MetadataValue, VariableName};

use crate::convert::py_to_json_value_for;
use crate::convert::{Fail, arg};
use pyo3::types::PyDict;

pub(crate) fn extract_string_map(
    value: &Bound<'_, PyAny>,
) -> Result<BTreeMap<String, InputValue>, Fail> {
    let dict: Bound<'_, PyDict> = arg("convert.context", value)?;
    let mut vars = BTreeMap::new();
    for (key, value) in dict.iter() {
        let key: String = arg("convert.context.key", &key)?;
        let value = py_to_json_value_for(None, &value)?;
        vars.insert(key, value);
    }
    Ok(vars)
}

pub(crate) fn extract_var_map(
    id: &'static str,
    value: Option<&Bound<'_, PyAny>>,
) -> Result<BTreeMap<VariableName, InputValue>, Fail> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    let dict: Bound<'_, PyDict> = arg(id, value)?;
    let mut vars = BTreeMap::new();
    for (key, value) in dict.iter() {
        let key: String = arg("convert.variables.key", &key)?;
        let variable = VariableName::new(key)?;
        let input = py_to_json_value_for(None, &value)?;
        vars.insert(variable, input);
    }
    Ok(vars)
}

pub(crate) fn extract_metadata_map(
    value: Option<&Bound<'_, PyAny>>,
) -> Result<BTreeMap<String, MetadataValue>, Fail> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    let dict: Bound<'_, PyDict> = arg("convert.metadata", value)?;
    let mut metadata = BTreeMap::new();
    for (key, value) in dict.iter() {
        let key: String = arg("convert.metadata.key", &key)?;
        let json = py_to_json_value_for(None, &value)?;
        metadata.insert(key, MetadataValue::from(json));
    }
    Ok(metadata)
}
