use super::{VarFileDecodeError, json};
use crate::yaml_events;

pub(super) type DecodedVarObject = Vec<(String, crate::InputValue)>;

pub(super) enum DecodedInput {
    Json(serde_json::Value),
    Yaml(Option<yaml_events::Yaml>),
}

pub(super) fn decode_var_file(contents: &str) -> Result<DecodedVarObject, VarFileDecodeError> {
    match decode_input(contents)? {
        DecodedInput::Json(value) => json::decode_json_object(value),
        DecodedInput::Yaml(Some(value @ yaml_events::Yaml::Map(..))) => {
            let value = into_input(value, "")?;
            json::decode_json_object(value)
        }
        DecodedInput::Yaml(_) => Err(VarFileDecodeError::NotAnObject),
    }
}

pub(super) fn decode_input(contents: &str) -> Result<DecodedInput, VarFileDecodeError> {
    if let Ok(value) = crate::json_strict::parse(contents)
        && json_integers_in_range(contents)
    {
        return Ok(DecodedInput::Json(value));
    }
    // JSON is YAML: an out-of-range integer and duplicate key are reported by the one decoder
    // that preserves source locations and key paths.
    yaml_events::parse(contents, yaml_events::Policy::VAR_FILE)
        .map(DecodedInput::Yaml)
        .map_err(map_yaml_error)
}

pub(super) fn into_input(
    value: yaml_events::Yaml,
    path: &str,
) -> Result<crate::InputValue, VarFileDecodeError> {
    value.into_input(path).map_err(|error| {
        let message = match error.kind {
            yaml_events::YamlErrorKind::NonStringKey => "expected object/map keys to be strings",
            _ => "expected a JSON-compatible number",
        };
        VarFileDecodeError::At {
            path: error.path,
            line: error.line,
            column: error.column,
            error: Box::new(VarFileDecodeError::Shape {
                error: sc_error::Error::from_code(crate::codes::ERR_VAL_OBJECT_SHAPE, message),
            }),
        }
    })
}

pub(super) fn map_yaml_error(error: yaml_events::YamlError) -> VarFileDecodeError {
    let yaml_events::YamlError {
        kind,
        line,
        column,
        path,
        ..
    } = error;
    let mapped = match kind {
        yaml_events::YamlErrorKind::MergeKey => {
            VarFileDecodeError::UnsupportedYamlMergeKey { line, column }
        }
        yaml_events::YamlErrorKind::OutOfRangeInteger(value) => {
            VarFileDecodeError::OutOfRangeInteger { value }
        }
        yaml_events::YamlErrorKind::TooDeep => VarFileDecodeError::RecursionLimit,
        yaml_events::YamlErrorKind::TooManyNodes => {
            VarFileDecodeError::InvalidFormat("YAML node limit exceeded".to_owned())
        }
        yaml_events::YamlErrorKind::DuplicateKey(key) => VarFileDecodeError::InvalidFormat(
            sc_error::fill(crate::messages::DUPLICATE_MAPPING_KEY, &[&key]),
        ),
        yaml_events::YamlErrorKind::NonStringKey => VarFileDecodeError::Shape {
            error: sc_error::Error::from_code(
                crate::codes::ERR_VAL_OBJECT_SHAPE,
                "expected object/map keys to be strings",
            ),
        },
        _ => VarFileDecodeError::InvalidFormat("YAML syntax error".to_owned()),
    };
    VarFileDecodeError::At {
        path,
        line,
        column,
        error: Box::new(mapped),
    }
}

/// The one integer rule for both grammars: an integer literal is an `i64` or a `u64`, or it is
/// `OutOfRangeInteger`. It is never an `f64`. `text` is the literal as written, `digits` its
/// magnitude in `radix`.
/// `serde_json` hands every integer past `u64` up as an `f64`, so the integer tokens of a valid
/// JSON document are classified here (false: one is out of range, and the YAML decoder, which
/// locates it, reports it), by token: strings are skipped, and a token with `.`, `e`
/// or `E` is a float.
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
                if yaml_events::integer(token.starts_with('-'), 10, digits).is_none() {
                    return false;
                }
            }
        }
    }
    true
}
