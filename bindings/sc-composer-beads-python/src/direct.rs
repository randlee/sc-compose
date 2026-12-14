use std::path::PathBuf;

use pyo3::prelude::*;
use sc_composer_beads::{BeadId, BeadOperation, BeadRenderBy, DirectPourInput, run_direct_pour};

use super::{
    PyBeadComposeReceipt, coerce_path, load_execution_config, parse_bead_variables,
    rust_error_to_pyerr, warn_cleanup_error, warn_diagnostics,
};

/// Execute a formula using the direct-pour Beads interface.
#[pyfunction(signature = (formula, *, variables=None, root=None, dry_run=false, render_by=None, strict=false, allow_uncommitted=false))]
pub(super) fn pour_formula(
    formula: &Bound<'_, PyAny>,
    variables: Option<&Bound<'_, PyAny>>,
    root: Option<&Bound<'_, PyAny>>,
    dry_run: bool,
    render_by: Option<&str>,
    strict: bool,
    allow_uncommitted: bool,
) -> PyResult<PyBeadComposeReceipt> {
    let py = formula.py();
    let formula = coerce_path(py, formula, "formula")?;
    let operand = formula.to_string_lossy().into_owned();
    let variables = variables
        .map(|value| parse_bead_variables(py, Some(value)))
        .transpose()?
        .unwrap_or_default();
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
    let render_by = BeadRenderBy::try_from(render_by.unwrap_or("sc-compose"))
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
    let outcome = py.detach(|| run_direct_pour(input)).map_err(|error| {
        warn_cleanup_error(py, &error).unwrap_or_else(|| rust_error_to_pyerr(py, &error))
    })?;
    warn_diagnostics(py, &outcome.diagnostics)?;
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
