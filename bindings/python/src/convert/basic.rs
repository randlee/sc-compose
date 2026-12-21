use std::collections::BTreeMap;

use pyo3::prelude::*;
use sc_composer::{InputValue, NamedTemplateAsset, ProfileName, VariableName};

use super::arguments::param;
use crate::convert::helpers::collect_optional;
use crate::convert::maps::extract_var_map;
use crate::convert::{Fail, arg, arg_error};
use crate::errors::compose_error_to_pyerr;
use crate::types::{PyNamedTemplateAsset, PyPassConfig, PyProfileName, PyVariableName};

pub(crate) fn extract_supporting_templates(
    id: &'static str,
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<NamedTemplateAsset>> {
    collect_optional(id, value, |item| {
        let asset: PyRef<'_, PyNamedTemplateAsset> =
            arg("convert.supporting_templates.item", item)?;
        Ok(asset.inner.clone())
    })
}

pub(crate) fn extract_profile_name(value: &Bound<'_, PyAny>) -> PyResult<ProfileName> {
    if let Ok(profile_name) = value.extract::<PyRef<'_, PyProfileName>>() {
        return Ok(profile_name.inner.clone());
    }
    let value: String = arg("ComposeMode.profile.name", value)?;
    ProfileName::new(value).map_err(compose_error_to_pyerr)
}

pub(crate) fn extract_variable_names(
    outer_id: &'static str,
    item_id: &'static str,
    value: Option<&Bound<'_, PyAny>>,
) -> Result<Vec<VariableName>, Fail> {
    collect_optional(outer_id, value, |item| {
        if let Ok(variable) = item.extract::<PyRef<'_, PyVariableName>>() {
            return Ok(variable.inner.clone());
        }
        let raw: String = arg(item_id, item)?;
        VariableName::for_argument(&param(item_id).name, raw).map_err(Fail::from)
    })
}

pub(crate) fn extract_pass_configs(
    id: &'static str,
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<sc_composer::PassConfig>> {
    collect_optional(id, value, |item| {
        let pass: PyRef<'_, PyPassConfig> = arg("convert.passes.item", item)?;
        Ok(pass.inner.clone())
    })
}

type PassContexts = Vec<(u8, BTreeMap<VariableName, InputValue>)>;

pub(crate) fn extract_pass_contexts(
    id: &'static str,
    value: &Bound<'_, PyAny>,
) -> Result<PassContexts, Fail> {
    let items = value
        .try_iter()
        .map_err(|cause| arg_error(id, value, cause))?;
    let mut contexts = Vec::new();
    for item in items {
        let item = item.map_err(|cause| arg_error(id, value, cause))?;
        let (pass, variables): (Bound<'_, PyAny>, Bound<'_, PyAny>) =
            arg("convert.contexts.item", &item)?;
        let pass_number = arg("convert.contexts.pass_number", &pass)?;
        contexts.push((
            pass_number,
            extract_var_map("convert.variables", Some(&variables))?,
        ));
    }
    Ok(contexts)
}
