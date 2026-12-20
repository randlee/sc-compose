//! Preserve JSON depth-error precedence ahead of native parsing.
//! Deep malformed input also reports the limit before an earlier syntax error.

use super::super::pipeline::MAXIMUM_NESTING_DEPTH;
use super::{ComposeError, ERRORS};
use crate::messages::JSON_NESTING_DEPTH;

pub(super) fn validate_parse_depth(source: &str) -> Result<(), ComposeError> {
    if crate::render_check::excessive_json_depth(source, MAXIMUM_NESTING_DEPTH).is_some() {
        return Err(ERRORS.input_limit.error(sc_error::fill(
            JSON_NESTING_DEPTH,
            &[&MAXIMUM_NESTING_DEPTH],
        )));
    }
    Ok(())
}
