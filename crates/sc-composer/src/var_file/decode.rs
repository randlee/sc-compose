use crate::messages::{
    DUPLICATE_MAPPING_KEY, INVALID_VAR_FILE_2, JSON_INTEGER_IS, UNSUPPORTED_YAML_MERGE,
    VAR_FILE_AT_LINE,
};
use crate::yaml_events;

pub(super) type DecodedVarObject = Vec<(String, crate::InputValue)>;

pub(super) enum DecodedInput {
    Json(serde_json::Value),
    Yaml(Option<yaml_events::Yaml>),
}

pub(super) fn decode_var_file(contents: &str) -> Result<DecodedVarObject, sc_error::Error> {
    let value = match decode_input(contents)? {
        DecodedInput::Json(value) => value,
        DecodedInput::Yaml(Some(value @ yaml_events::Yaml::Map(..))) => into_input(value, "")?,
        DecodedInput::Yaml(_) => serde_json::Value::Null,
    };
    let serde_json::Value::Object(object) = value else {
        return Err(crate::codes::err_config_varfile(
            "var-file top-level value must be an object (JSON) or mapping (YAML)",
        ));
    };
    Ok(object.into_iter().collect())
}

pub(super) fn decode_input(contents: &str) -> Result<DecodedInput, sc_error::Error> {
    let text = match crate::json_strict::parse(contents) {
        Ok(value) if out_of_range_json_integer(contents).is_none() => {
            return Ok(DecodedInput::Json(value));
        }
        Ok(_) | Err(crate::json_strict::StrictJsonError::DuplicateKey { .. }) => {
            join_surrogates(contents)
        }
        Err(_) => contents.to_owned(),
    };
    yaml_events::parse(&text, yaml_events::Policy::VAR_FILE)
        .map(DecodedInput::Yaml)
        .map_err(map_yaml_error)
}

pub(crate) fn shape_error(error: &yaml_events::YamlError) -> sc_error::Error {
    let text = match error.kind {
        yaml_events::YamlErrorKind::NonStringKey => "expected object/map keys to be strings",
        _ => "expected a JSON-compatible number",
    };
    crate::codes::err_val_object_shape(text)
}

pub(super) fn into_input(
    value: yaml_events::Yaml,
    path: &str,
) -> Result<crate::InputValue, sc_error::Error> {
    value
        .into_input(path)
        .map_err(|error| located(shape_error(&error), &error.path, error.line, error.column))
}

/// Names the key path (`a.b[1]`) and the line and column where the document went wrong.
fn located(error: sc_error::Error, path: &str, line: usize, column: usize) -> sc_error::Error {
    let mut message = error.message().into_owned();
    if !path.is_empty() {
        message = sc_error::fill(INVALID_VAR_FILE_2, &[&path, &message]);
    }
    let message = sc_error::fill(VAR_FILE_AT_LINE, &[&message, &line, &column]);
    error.with_message(message)
}

pub(super) fn map_yaml_error(error: yaml_events::YamlError) -> sc_error::Error {
    let (line, column) = (error.line, error.column);
    let parse = |cause: &str| {
        crate::codes::err_config_parse("var-file must be valid JSON or YAML").with_source(cause)
    };
    let reason = error.reason();
    let mapped = match error.kind {
        yaml_events::YamlErrorKind::MergeKey => crate::codes::err_config_varfile(sc_error::fill(
            UNSUPPORTED_YAML_MERGE,
            &[&line, &column],
        )),
        yaml_events::YamlErrorKind::OutOfRangeInteger(value) => {
            crate::codes::err_config_varfile(sc_error::fill(JSON_INTEGER_IS, &[&value]))
        }
        yaml_events::YamlErrorKind::TooDeep => {
            crate::codes::err_config_varfile("var-file nesting exceeds the recursion limit")
        }
        yaml_events::YamlErrorKind::DuplicateKey(key) => {
            parse(&sc_error::fill(DUPLICATE_MAPPING_KEY, &[&key]))
        }
        _ => parse(&reason),
    };
    located(mapped, &error.path, line, column)
}

/// Return the first integer outside the i64/u64 range. Input must be valid JSON.
#[must_use]
pub fn out_of_range_json_integer(json: &str) -> Option<&str> {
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
                    return Some(token);
                }
            }
        }
    }
    None
}

/// Joins escaped surrogate pairs and pads after the string to preserve later columns.
fn join_surrogates(json: &str) -> String {
    let mut text = String::with_capacity(json.len());
    let (mut rest, mut in_string, mut lost) = (json, false, 0);
    while let Some(ch) = rest.chars().next() {
        let mut width = ch.len_utf8();
        if in_string && ch == '\\' {
            if let Some(joined) = rest
                .get(..12)
                .and_then(|pair| serde_json::from_str::<char>(&format!("\"{pair}\"")).ok())
            {
                text.push(joined);
                lost += 11;
                rest = &rest[12..];
                continue;
            }
            width += rest[1..].chars().next().map_or(0, char::len_utf8);
        } else if ch == '"' {
            in_string = !in_string;
        }
        text.push_str(&rest[..width]);
        rest = &rest[width..];
        if ch == '"' && !in_string {
            text.extend(std::iter::repeat_n(' ', std::mem::take(&mut lost)));
        }
    }
    text
}
