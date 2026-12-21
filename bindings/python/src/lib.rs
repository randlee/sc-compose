#![allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]

mod config;
mod convert;
mod enums;
mod errors;
mod exception_table;
mod functions;
mod packs;
mod reports;
mod types;
mod wire;

#[cfg(test)]
#[path = "../../../crates/test-support/catalog_json.rs"]
pub mod catalog_json;

#[cfg(test)]
#[path = "../../../crates/test-support/fs_fixture.rs"]
mod fs_fixture;

use pyo3::prelude::*;
use pyo3::types::PyList;
use sc_composer::BUILTIN_VARIABLE_NAMES;

#[pymodule]
#[pyo3(name = "_native")]
fn native(py: Python<'_>, module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add(
        "BUILTIN_VARIABLE_NAMES",
        PyList::new(py, BUILTIN_VARIABLE_NAMES)?,
    )?;

    module.add_class::<errors::PyScError>()?;
    errors::register(module)?;
    enums::register(module)?;
    types::register(module)?;
    functions::register(module)?;
    packs::register(module)?;
    reports::register(module)?;
    Ok(())
}
