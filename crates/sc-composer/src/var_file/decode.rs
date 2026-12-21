use serde_json::Number;

use super::{VarFileDecodeError, json, yaml_events};

pub(super) type DecodedVarObject = Vec<(String, crate::InputValue)>;

pub(super) fn decode_var_file(contents: &str) -> Result<DecodedVarObject, VarFileDecodeError> {
    json::decode_json_object(decode_input(contents)?)
}

pub(super) fn decode_input(contents: &str) -> Result<serde_json::Value, VarFileDecodeError> {
    if let Ok(value) = json::parse_json_value_rejecting_duplicate_keys(contents)
        && json_integers_in_range(contents)
    {
        return Ok(value);
    }
    // JSON is YAML: an out-of-range integer is reported by the one decoder that locates it.
    yaml_events::parse(contents)
}

/// The one integer rule for both grammars: an integer literal is an `i64` or a `u64`, or it is
/// `OutOfRangeInteger`. It is never an `f64`. `text` is the literal as written, `digits` its
/// magnitude in `radix`.
pub(super) fn integer(
    text: &str,
    negative: bool,
    radix: u32,
    digits: &str,
) -> Result<Number, VarFileDecodeError> {
    in_range(negative, radix, digits).ok_or_else(|| VarFileDecodeError::OutOfRangeInteger {
        value: text.to_owned(),
    })
}

fn in_range(negative: bool, radix: u32, digits: &str) -> Option<Number> {
    let magnitude = u128::from_str_radix(digits, radix).ok()?;
    if negative {
        i64::try_from(-i128::try_from(magnitude).ok()?)
            .ok()
            .map(Number::from)
    } else {
        u64::try_from(magnitude).ok().map(Number::from)
    }
}

/// `serde_json` hands every integer past `u64` up as an `f64`, so the integer tokens of a valid
/// JSON document are classified here (false: one is out of range, and the YAML decoder, which
/// locates it, reports it), by token: strings are skipped, and a token with `.`, `e`
/// or `E` is a float. Recorded debt `comp-lbzbe`: deleted once contexts are minijinja values.
fn json_integers_in_range(json: &str) -> bool {
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = json.char_indices().peekable();
    while let Some((start, character)) = chars.next() {
        if in_string {
            match (escaped, character) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
        } else if character == '"' {
            in_string = true;
        } else if character == '-' || character.is_ascii_digit() {
            let mut end = start + character.len_utf8();
            while let Some(&(at, next)) = chars.peek() {
                if !(next.is_ascii_digit() || matches!(next, '.' | 'e' | 'E' | '+' | '-')) {
                    break;
                }
                end = at + next.len_utf8();
                chars.next();
            }
            let token = &json[start..end];
            if !token.contains(['.', 'e', 'E']) {
                let digits = token.strip_prefix('-').unwrap_or(token);
                if in_range(token.starts_with('-'), 10, digits).is_none() {
                    return false;
                }
            }
        }
    }
    true
}
