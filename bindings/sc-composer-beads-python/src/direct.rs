use std::path::PathBuf;

use pyo3::prelude::*;
use sc_composer_beads::{BeadId, BeadOperation, BeadRenderBy, DirectPourInput, run_direct_pour};

use super::{
    PyBeadComposeReceipt, coerce_path, load_execution_config, parse_bead_variables,
    rust_error_to_pyerr,
};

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
        operand,
        working_directory,
        variables: parse_bead_variables(py, variables)?.into_iter().collect(),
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
