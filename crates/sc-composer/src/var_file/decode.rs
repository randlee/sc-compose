use serde_yaml::Number;

use super::{VarFileDecodeError, json, yaml_events};

pub(super) type DecodedVarObject = Vec<(
    Result<String, crate::ComposeError>,
    Result<crate::InputValue, crate::InvalidInputValueError>,
)>;

pub(super) enum DecodedInput {
    Json(serde_json::Value),
    Yaml(serde_yaml::Value),
}

pub(super) fn decode_var_file(contents: &str) -> Result<DecodedVarObject, VarFileDecodeError> {
    match decode_input(contents)? {
        DecodedInput::Json(value) => json::decode_json_object(value),
        DecodedInput::Yaml(value) => yaml_events::decode_yaml_object(value),
    }
}

pub(super) fn decode_input(contents: &str) -> Result<DecodedInput, VarFileDecodeError> {
    if let Ok(value) = json::parse_json_value_rejecting_duplicate_keys(contents) {
        json_integers_in_range(contents)?;
        return Ok(DecodedInput::Json(value));
    }
    yaml_events::parse(contents).map(DecodedInput::Yaml)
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
    let magnitude = u128::from_str_radix(digits, radix).ok();
    let number = if negative {
        magnitude
            .and_then(|m| i128::try_from(m).ok())
            .and_then(|m| i64::try_from(-m).ok())
            .map(Number::from)
    } else {
        magnitude
            .and_then(|m| u64::try_from(m).ok())
            .map(Number::from)
    };
    number.ok_or_else(|| VarFileDecodeError::OutOfRangeInteger {
        value: text.to_owned(),
    })
}

/// `serde_json` hands every integer past `u64` up as an `f64`, so the integer tokens of a valid
/// JSON document are classified here, by token: strings are skipped, and a token with `.`, `e`
/// or `E` is a float. Recorded debt `comp-lbzbe`: deleted once contexts are minijinja values.
fn json_integers_in_range(json: &str) -> Result<(), VarFileDecodeError> {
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
                integer(token, token.starts_with('-'), 10, digits)?;
            }
        }
    }
    Ok(())
}
