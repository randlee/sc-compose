//! Preserve JSON depth-error precedence ahead of native parsing.
//! Deep malformed input also reports the limit before an earlier syntax error.

use super::{ERRORS, ExtractError, MAX_JSON_NESTING_DEPTH};

pub(super) fn validate_parse_depth(source: &str) -> Result<(), ExtractError> {
    if crate::render_check::excessive_json_depth(source, MAX_JSON_NESTING_DEPTH).is_some() {
        return Err(ERRORS.input_limit.error(format!(
            "JSON nesting depth exceeds the maximum of {MAX_JSON_NESTING_DEPTH}"
        )));
    }
    Ok(())
}
