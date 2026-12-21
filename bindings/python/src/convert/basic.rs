use std::collections::BTreeMap;

use pyo3::prelude::*;
use sc_composer::{InputValue, NamedTemplateAsset, ProfileName, VariableName};

use crate::convert::helpers::collect_optional;
use crate::convert::maps::extract_var_map;

use crate::errors::validation_error_with_message;
use crate::types::{PyNamedTemplateAsset, PyPassConfig, PyProfileName, PyVariableName};

pub(crate) fn extract_supporting_templates(
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<NamedTemplateAsset>> {
    collect_optional(value, |item| {
        Ok(item
            .extract::<PyRef<'_, PyNamedTemplateAsset>>()?
            .inner
            .clone())
    })
}

pub(crate) fn extract_profile_name(value: &Bound<'_, PyAny>) -> PyResult<ProfileName> {
    if let Ok(profile_name) = value.extract::<PyRef<'_, PyProfileName>>() {
        return Ok(profile_name.inner.clone());
    }
    let value = value.extract::<String>()?;
    PyProfileName::new(&value).map(|name| name.inner)
}

pub(crate) fn extract_variable_names(
    value: Option<&Bound<'_, PyAny>>,
    field: &str,
) -> PyResult<Vec<VariableName>> {
    collect_optional(value, |item| {
        if let Ok(variable) = item.extract::<PyRef<'_, PyVariableName>>() {
            return Ok(variable.inner.clone());
        }
        let given = item.get_type().name()?;
        let raw = item.extract::<String>().map_err(|_error| {
            validation_error_with_message(
                "strings or VariableName instances",
                &given,
                format!("{field} entries must be strings or VariableName instances"),
            )
        })?;
        VariableName::new(raw.clone()).map_err(|error| {
            validation_error_with_message("a non-empty variable identifier", &raw, error)
        })
    })
}

pub(crate) fn extract_pass_configs(
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<sc_composer::PassConfig>> {
    collect_optional(value, |item| {
        let given = item.get_type().name()?;
        item.extract::<PyRef<'_, PyPassConfig>>()
            .map(|pass| pass.inner.clone())
            .map_err(|_error| {
                validation_error_with_message(
                    "PassConfig instances",
                    &given,
                    "passes entries must be PassConfig instances",
                )
            })
    })
}

pub(crate) fn extract_pass_contexts(
    value: &Bound<'_, PyAny>,
) -> PyResult<Vec<(u8, BTreeMap<VariableName, InputValue>)>> {
    let mut contexts = Vec::new();
    for item in value.try_iter()? {
        let item = item?;
        let given = item.get_type().name()?;
        let pair = item.cast::<pyo3::types::PyTuple>().map_err(|_error| {
            validation_error_with_message(
                "(pass_number, variables) tuples",
                &given,
                "contexts entries must be (pass_number, variables) tuples",
            )
        })?;
        if pair.len() != 2 {
            return Err(validation_error_with_message(
                "a tuple with exactly two items",
                format!("{} items", pair.len()),
                "contexts entries must contain exactly two items",
            ));
        }
        let pass = pair.get_item(0)?;
        let given = pass.get_type().name()?;
        let pass_number = pass.extract::<u8>().map_err(|_error| {
            validation_error_with_message(
                "an integer from 0 through 255",
                &given,
                "context pass numbers must be integers",
            )
        })?;
        let variables = extract_var_map(Some(&pair.get_item(1)?))?;
        contexts.push((pass_number, variables));
    }
    Ok(contexts)
}
