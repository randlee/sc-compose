//! Shared private input-size validation for structural extractors.

use super::ExtractError;
use crate::messages::INPUT_IS_BYTES;

pub(super) fn validate_input_size(
    source: &str,
    label: &str,
    format: &str,
    maximum_bytes: usize,
    input_limit_error: &super::error::ErrorSpec,
) -> Result<(), ExtractError> {
    if source.len() > maximum_bytes {
        return Err(input_limit_error.error(crate::fill(
            INPUT_IS_BYTES,
            &[&format, &label, &source.len(), &maximum_bytes],
        )));
    }
    Ok(())
}
