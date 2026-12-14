use pyo3::prelude::*;
use pyo3::types::{PyInt, PyList, PyTuple};
use sc_composer::InputValue;

use crate::errors::validation_error;

pub(crate) fn extract_json_context(value: &Bound<'_, PyAny>) -> PyResult<InputValue> {
    py_to_json_value(value)
}

pub(crate) fn json_to_py(py: Python<'_>, value: &impl serde::Serialize) -> PyResult<Py<PyAny>> {
    let json = serde_json::to_string(value).map_err(|error| {
        crate::errors::config_error(error.to_string(), Some("ERR_CONFIG_PARSE"))
    })?;
    Ok(py.import("json")?.call_method1("loads", (json,))?.unbind())
}

pub(crate) fn py_to_json_value(value: &Bound<'_, PyAny>) -> PyResult<serde_json::Value> {
    py_to_json_value_at_depth(value, 0)
}

fn py_to_json_value_at_depth(
    value: &Bound<'_, PyAny>,
    depth: usize,
) -> PyResult<serde_json::Value> {
    if depth > sc_composer::render_check::MAX_JSON_NESTING_DEPTH {
        return Err(validation_error(
            format!(
                "Python input nesting exceeds the maximum of {}",
                sc_composer::render_check::MAX_JSON_NESTING_DEPTH
            ),
            None,
        ));
    }
    if value.is_none() {
        return Ok(serde_json::Value::Null);
    }
    if let Ok(value) = value.extract::<bool>() {
        return Ok(serde_json::Value::Bool(value));
    }
    if value.is_instance_of::<PyInt>() {
        if let Ok(value) = value.extract::<i64>() {
            return Ok(serde_json::Value::Number(value.into()));
        }
        if let Ok(value) = value.extract::<u64>() {
            return Ok(serde_json::Value::Number(value.into()));
        }
        return Err(validation_error(
            "integer values must fit in the JSON signed or unsigned 64-bit range".to_owned(),
            None,
        ));
    }
    if let Ok(value) = value.extract::<f64>() {
        let number = serde_json::Number::from_f64(value).ok_or_else(|| {
            validation_error("floating-point values must be finite".to_owned(), None)
        })?;
        return Ok(serde_json::Value::Number(number));
    }
    if let Ok(value) = value.extract::<String>() {
        return Ok(serde_json::Value::String(value));
    }
    let py = value.py();
    let mapping_type = py.import("collections.abc")?.getattr("Mapping")?;
    if value.is_instance(&mapping_type)? {
        let mut object = serde_json::Map::new();
        let items = value.call_method0("items")?.try_iter()?;
        for item in items {
            let item = item?;
            let key = item.get_item(0)?;
            let value = item.get_item(1)?;
            let key = key.extract::<String>().map_err(|_error| {
                validation_error("object keys must be strings".to_owned(), None)
            })?;
            object.insert(key, py_to_json_value_at_depth(&value, depth + 1)?);
        }
        return Ok(serde_json::Value::Object(object));
    }

    if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
        let sequence = value.try_iter()?;
        let mut items = Vec::new();
        for item in sequence {
            items.push(py_to_json_value_at_depth(&item?, depth + 1)?);
        }
        return Ok(serde_json::Value::Array(items));
    }

    Err(validation_error(
        format!(
            "unsupported Python value type for compose input: {}",
            value.get_type().name()?
        ),
        None,
    ))
}
