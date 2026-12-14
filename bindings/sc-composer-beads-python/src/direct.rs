use std::collections::BTreeMap;
use std::path::PathBuf;

use pyo3::prelude::*;
use pyo3::types::PyDict;
use sc_composer_beads::{BeadId, BeadOperation, BeadRenderBy, DirectPourInput, run_direct_pour};

use super::{
    PyBeadComposeReceipt, coerce_path, load_execution_config, request_error, rust_error_to_pyerr,
};

fn bead_variables(
    py: Python<'_>,
    variables: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<(String, String)>> {
    let Some(variables) = variables else {
        return Ok(Vec::new());
    };
    let dictionary = py
        .import("builtins")?
        .getattr("dict")?
        .call1((variables,))
        .map_err(|_error| request_error(py, "variables must be a string mapping"))?;
    let dictionary = dictionary
        .cast::<PyDict>()
        .map_err(|_error| request_error(py, "variables must be a string mapping"))?;
    let mut parsed = BTreeMap::new();
    for (key, value) in dictionary.iter() {
        let key = key
            .extract::<String>()
            .map_err(|_error| request_error(py, "variables keys must be strings"))?;
        let value = value
            .extract::<String>()
            .map_err(|_error| request_error(py, "variables values must be strings"))?;
        parsed.insert(key, value);
    }
    Ok(parsed.into_iter().collect())
}

#[pyfunction(signature = (formula, *, variables=None, root=None, dry_run=false))]
pub(super) fn pour_formula(
    py: Python<'_>,
    formula: &Bound<'_, PyAny>,
    variables: Option<&Bound<'_, PyAny>>,
    root: Option<&Bound<'_, PyAny>>,
    dry_run: bool,
) -> PyResult<PyBeadComposeReceipt> {
    let formula = coerce_path(py, formula, "formula")?;
    let operand = formula.to_string_lossy().into_owned();
    let parent = root
        .map(|value| {
            coerce_path(py, value, "root").and_then(|path| {
                BeadId::new(path.to_string_lossy().into_owned())
                    .map_err(|error| rust_error_to_pyerr(py, &error))
            })
        })
        .transpose()?;
    let working_directory = PathBuf::from(".");
    let (allowed_roots, bd_executable) = load_execution_config(py, &working_directory)?;
    let input = DirectPourInput {
        operand: Some(operand),
        working_directory,
        variables: bead_variables(py, variables)?,
        operation: if dry_run {
            BeadOperation::PreviewPour
        } else {
            BeadOperation::Pour
        },
        parent,
        render_by: BeadRenderBy::ScCompose,
        strict: false,
        allow_uncommitted: false,
        bd_executable,
        allowed_roots,
    };
    let outcome = py
        .detach(|| run_direct_pour(input))
        .map_err(|error| rust_error_to_pyerr(py, &error))?;
    PyBeadComposeReceipt::from_rust(py, outcome.receipt)
}
