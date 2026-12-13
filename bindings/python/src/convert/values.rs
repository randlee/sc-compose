use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyInt, PyList, PyTuple};

use crate::errors::{config_error, validation_error};

pub(crate) fn json_to_py<T: serde::Serialize + ?Sized>(
    py: Python<'_>,
    value: &T,
) -> PyResult<Py<PyAny>> {
    let map_error =
        |error: &dyn std::fmt::Display| config_error(error.to_string(), Some("ERR_CONFIG_PARSE"));
    let serialized = serde_json::to_string(value).map_err(|error| map_error(&error))?;
    let json = py.import("json").map_err(|error| map_error(&error))?;
    Ok(json
        .call_method1("loads", (serialized,))
        .map_err(|error| map_error(&error))?
        .unbind())
}

pub(crate) fn py_to_json_value(value: &Bound<'_, PyAny>) -> PyResult<serde_json::Value> {
    input_at_depth(value, 0)
}

fn input_at_depth(value: &Bound<'_, PyAny>, depth: usize) -> PyResult<serde_json::Value> {
    if depth > 128 {
        return Err(validation_error(
            "compose input exceeds maximum nesting depth of 128".to_owned(),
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
        return value
            .extract::<i64>()
            .map(|value| serde_json::Value::Number(value.into()))
            .or_else(|_| {
                value
                    .extract::<u64>()
                    .map(|value| serde_json::Value::Number(value.into()))
            })
            .map_err(|_error| {
                validation_error(
                    "integer values must fit in signed or unsigned 64-bit range".to_owned(),
                    None,
                )
            });
    }
    if value.is_instance_of::<PyFloat>() {
        let number = serde_json::Number::from_f64(value.extract::<f64>()?).ok_or_else(|| {
            validation_error("floating-point values must be finite".to_owned(), None)
        })?;
        return Ok(serde_json::Value::Number(number));
    }
    if let Ok(value) = value.extract::<String>() {
        return Ok(serde_json::Value::String(value));
    }
    if let Ok(dict) = value.cast::<PyDict>() {
        let mut object = serde_json::Map::new();
        for (key, value) in dict.iter() {
            let key = key.extract::<String>().map_err(|_error| {
                validation_error("object keys must be strings".to_owned(), None)
            })?;
            object.insert(key, input_at_depth(&value, depth + 1)?);
        }
        return Ok(serde_json::Value::Object(object));
    }
    if let Ok(list) = value.cast::<PyList>() {
        return list
            .iter()
            .map(|item| input_at_depth(&item, depth + 1))
            .collect::<PyResult<Vec<_>>>()
            .map(serde_json::Value::Array);
    }
    if let Ok(tuple) = value.cast::<PyTuple>() {
        return tuple
            .iter()
            .map(|item| input_at_depth(&item, depth + 1))
            .collect::<PyResult<Vec<_>>>()
            .map(serde_json::Value::Array);
    }
    Err(validation_error(
        format!(
            "unsupported Python value type for compose input: {}",
            value.get_type().name()?
        ),
        None,
    ))
}
