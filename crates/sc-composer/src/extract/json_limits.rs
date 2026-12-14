//! Preserve JSON depth-error precedence ahead of native parsing.
//! Deep malformed input also reports the limit before an earlier syntax error.

use super::{ERRORS, ExtractError, MAX_JSON_NESTING_DEPTH};

pub(super) fn validate_parse_depth(source: &str) -> Result<(), ExtractError> {
    let mut depth = 0;
    let mut in_string = false;
    let mut escaped = false;
    for byte in source.bytes() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_JSON_NESTING_DEPTH {
                    return Err(ERRORS.input_limit.error(format!(
                        "JSON nesting depth exceeds the maximum of {MAX_JSON_NESTING_DEPTH}"
                    )));
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}
