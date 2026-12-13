//! Private JSON extraction input-limit validation.

use super::{ERRORS, ExtractError, MAX_JSON_INPUT_BYTES, MAX_JSON_NESTING_DEPTH};

pub(super) fn validate_input_size(source: &str, label: &str) -> Result<(), ExtractError> {
    super::super::input_limits::validate_input_size(
        source,
        label,
        "JSON",
        MAX_JSON_INPUT_BYTES,
        |message| ERRORS.input_limit.error(message),
    )
}

pub(super) fn validate_parse_depth(source: &str) -> Result<(), ExtractError> {
    if crate::json_depth::excessive_json_depth(source, MAX_JSON_NESTING_DEPTH).is_some() {
        return Err(ERRORS.input_limit.error(format!(
            "JSON nesting depth exceeds the maximum of {MAX_JSON_NESTING_DEPTH}"
        )));
    }
    Ok(())
}
