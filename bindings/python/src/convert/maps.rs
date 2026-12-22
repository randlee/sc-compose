use std::collections::BTreeMap;

use pyo3::prelude::*;
use pyo3::types::PyDict;
use sc_composer::{InputValue, MetadataValue, VariableName};

use crate::convert::py_to_json_value_for;
use crate::convert::{Fail, arg};

fn map_entries<K: Ord>(
    dict: &Bound<'_, PyDict>,
    key: impl Fn(&Bound<'_, PyAny>) -> Result<K, Fail>,
) -> Result<BTreeMap<K, InputValue>, Fail> {
    dict.copy()?
        .iter()
        .map(|(name, value)| Ok((key(&name)?, py_to_json_value_for(None, &value)?)))
        .collect()
}

pub(crate) fn extract_string_map(
    value: &Bound<'_, PyAny>,
) -> Result<BTreeMap<String, InputValue>, Fail> {
    map_entries(&arg("convert.context", value)?, |key| {
        arg("convert.context.key", key)
    })
}

pub(crate) fn extract_var_map(
    id: &'static str,
    value: Option<&Bound<'_, PyAny>>,
) -> Result<BTreeMap<VariableName, InputValue>, Fail> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    map_entries(&arg(id, value)?, |key| {
        Ok(VariableName::new(arg::<String>(
            "convert.variables.key",
            key,
        )?)?)
    })
}

pub(crate) fn extract_metadata_map(
    value: Option<&Bound<'_, PyAny>>,
) -> Result<BTreeMap<String, MetadataValue>, Fail> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    Ok(map_entries(&arg("convert.metadata", value)?, |key| {
        arg::<String>("convert.metadata.key", key)
    })?
    .into_iter()
    .map(|(key, value)| (key, MetadataValue::from(value)))
    .collect())
}
