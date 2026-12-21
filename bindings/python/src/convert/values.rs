use pyo3::PyTypeInfo;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt, PyList, PyMapping, PyString, PyTuple, PyType};

use super::arguments::special;
use super::{Fail, arg, arg_error};

pub(crate) fn json_to_py(py: Python<'_>, value: &impl serde::Serialize) -> PyResult<Py<PyAny>> {
    let json = serde_json::to_string(value).map_err(crate::errors::serde_failure(
        "failed to serialize Python result",
    ))?;
    Ok(py.import("json")?.call_method1("loads", (json,))?.unbind())
}

pub(crate) fn py_to_json_value_for(
    id: impl Into<Option<&'static str>>,
    value: &Bound<'_, PyAny>,
) -> Result<serde_json::Value, Fail> {
    py_to_json_value_at_depth(value, 0, id.into())
}

fn py_to_json_value_at_depth(
    value: &Bound<'_, PyAny>,
    depth: usize,
    outer: Option<&'static str>,
) -> Result<serde_json::Value, Fail> {
    if depth > sc_composer::render_check::MAX_JSON_NESTING_DEPTH {
        return Err(arg_error(outer.unwrap_or("value.depth"), value, None));
    }
    if value.is_none() {
        return Ok(serde_json::Value::Null);
    }
    if value.is_instance_of::<PyBool>() {
        return Ok(serde_json::Value::Bool(value.is_truthy()?));
    }
    if value.is_instance_of::<PyInt>() {
        if let Ok(value) = value.extract::<i64>() {
            return Ok(serde_json::Value::Number(value.into()));
        }
        let id = outer.unwrap_or("value.integer");
        return value
            .extract::<u64>()
            .map(|number| serde_json::Value::Number(number.into()))
            .map_err(|cause| arg_error(id, value, cause));
    }
    // Try the numeric conversion once, before strings, mappings and sequences.
    let id = outer.unwrap_or("value.float");
    match value.extract::<f64>() {
        Ok(number) => {
            let number =
                serde_json::Number::from_f64(number).ok_or_else(|| arg_error(id, value, None))?;
            return Ok(serde_json::Value::Number(number));
        }
        Err(cause) => {
            if special(value.py(), &cause) {
                return Err(Fail::Raise(cause));
            }
            if has_numeric_protocol(value).map_err(|cause| arg_error(id, value, cause))? {
                return Err(arg_error(id, value, cause));
            }
        }
    }
    if value.is_instance_of::<PyString>() {
        let id = outer.unwrap_or("value.string");
        return value
            .extract::<String>()
            .map(serde_json::Value::String)
            .map_err(|cause| arg_error(id, value, cause));
    }
    let id = outer.unwrap_or("value.mapping");
    let mapping = value
        .is_instance(PyMapping::type_object(value.py()).as_any())
        .map_err(|cause| arg_error(id, value, cause))?;
    if mapping {
        return mapping_to_json(value, depth, id);
    }
    if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
        let id = outer.unwrap_or("value.sequence");
        let fail = |cause| arg_error(id, value, cause);
        let sequence = value.try_iter().map_err(fail)?;
        let mut items = Vec::new();
        for item in sequence {
            let item = item.map_err(fail)?;
            items.push(py_to_json_value_at_depth(&item, depth + 1, None)?);
        }
        return Ok(serde_json::Value::Array(items));
    }
    Err(arg_error(outer.unwrap_or("value.unsupported"), value, None))
}

/// Inspect only native MRO/dictionary descriptors after a numeric extraction failed.
fn has_numeric_protocol(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let type_dict = PyType::type_object(value.py()).getattr("__dict__")?;
    let mro = type_dict
        .get_item("__mro__")?
        .call_method1("__get__", (value.get_type(),))?;
    let dictionary = type_dict.get_item("__dict__")?;
    for class in mro.try_iter()? {
        let own = dictionary.call_method1("__get__", (class?,))?;
        if own.contains("__float__")? || own.contains("__index__")? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn mapping_to_json(
    value: &Bound<'_, PyAny>,
    depth: usize,
    id: &'static str,
) -> Result<serde_json::Value, Fail> {
    let fail = |cause| arg_error(id, value, cause);
    let mut object = serde_json::Map::new();
    let entries = value
        .call_method0("items")
        .and_then(|items| items.try_iter())
        .map_err(fail)?;
    for item in entries {
        let item = item.map_err(fail)?;
        let key = item.get_item(0).map_err(fail)?;
        let item_value = item.get_item(1).map_err(fail)?;
        let key: String = arg("value.mapping.key", &key)?;
        object.insert(
            key,
            py_to_json_value_at_depth(&item_value, depth + 1, None)?,
        );
    }
    Ok(serde_json::Value::Object(object))
}
