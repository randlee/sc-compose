use std::path::PathBuf;

use pyo3::prelude::*;
use pyo3::types::PyDict;
use sc_composer_beads::{BeadId, BeadOperation, BeadRenderBy, DirectPourInput, run_direct_pour};

use super::{
    PyBeadComposeReceipt, coerce_path, load_execution_config, parse_bead_variables,
    rust_error_to_pyerr,
};

#[pyfunction(name = "_pour_formula", signature = (formula, options))]
pub(super) fn pour_formula(
    py: Python<'_>,
    formula: &Bound<'_, PyAny>,
    options: &Bound<'_, PyDict>,
) -> PyResult<PyBeadComposeReceipt> {
    let formula = coerce_path(py, formula, "formula")?;
    let operand = formula.to_string_lossy().into_owned();
    let variables = options.get_item("variables")?;
    let variables = variables
        .as_ref()
        .map(|value| parse_bead_variables(py, Some(value)))
        .transpose()?
        .unwrap_or_default();
    let root = options.get_item("root")?;
    let parent = root
        .as_ref()
        .map(|value| {
            coerce_path(py, value, "root").and_then(|path| {
                BeadId::new(path.to_string_lossy().into_owned())
                    .map_err(|error| rust_error_to_pyerr(py, &error))
            })
        })
        .transpose()?;
    let dry_run = options
        .get_item("dry_run")?
        .map(|value| value.extract::<bool>())
        .transpose()?
        .unwrap_or(false);
    let render_by = options
        .get_item("render_by")?
        .map(|value| value.extract::<String>())
        .transpose()?
        .unwrap_or_else(|| "sc-compose".to_owned());
    let strict = options
        .get_item("strict")?
        .map(|value| value.extract::<bool>())
        .transpose()?
        .unwrap_or(false);
    let allow_uncommitted = options
        .get_item("allow_uncommitted")?
        .map(|value| value.extract::<bool>())
        .transpose()?
        .unwrap_or(false);
    let working_directory = PathBuf::from(".");
    let (allowed_roots, bd_executable) = load_execution_config(py, &working_directory)?;
    let render_by = BeadRenderBy::try_from(render_by.as_str())
        .map_err(|message| super::request_error(py, message))?;
    let input = DirectPourInput {
        operand,
        working_directory,
        variables: variables.into_iter().collect(),
        operation: if dry_run {
            BeadOperation::PreviewPour
        } else {
            BeadOperation::Pour
        },
        parent,
        render_by,
        strict,
        allow_uncommitted,
        bd_executable,
        allowed_roots,
    };
    let outcome = py
        .detach(|| run_direct_pour(input))
        .map_err(|error| rust_error_to_pyerr(py, &error))?;
    PyBeadComposeReceipt::from_rust_with_extras(
        py,
        outcome.receipt,
        outcome.refusal.as_ref(),
        outcome
            .ephemeral_paths
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )
}
