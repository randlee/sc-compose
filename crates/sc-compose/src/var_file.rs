use std::collections::BTreeMap;
use std::path::Path;

use crate::CommandError;
use sc_composer::{InputValue, VariableName};

pub(crate) fn load_var_file(
    path: &Path,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    sc_composer::load_var_file(path).map_err(|error| CommandError::compose(error.into()))
}

pub(crate) fn parse_var_file_contents(
    contents: &str,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    sc_composer::parse_var_file_contents(contents)
        .map_err(|error| CommandError::compose(error.into()))
}
