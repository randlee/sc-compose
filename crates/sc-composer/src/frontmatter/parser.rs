//! Frontmatter delimiter scanning and stacked-header parsing.

use crate::VariableName;
use crate::details::ErrorExt;
use crate::diagnostics::{Diagnostic, DiagnosticSeverity};
use crate::error::{ComposeError, RecoveryHint, RecoveryHintKind};
use crate::messages::FAILED_TO_PARSE_2;

use super::model::{FRONTMATTER_PARSE_MESSAGE, ParsedTemplate, RawFrontmatter, frontmatter_error};
use crate::yaml_events::{Policy, Resolved, SourceLocation, Yaml};

/// Parse a full template document and normalize its frontmatter if present.
///
/// # Errors
///
/// Returns [`ComposeError`] when the frontmatter block is malformed, missing a
/// terminating delimiter, or contains values outside the supported schema.
pub fn parse_template_document(input: &str) -> Result<ParsedTemplate, ComposeError> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let Some((frontmatter_texts, body)) = split_frontmatter(input)? else {
        return Ok(ParsedTemplate {
            passes: Vec::new(),
            body: input.to_owned(),
        });
    };

    let mut passes = Vec::with_capacity(frontmatter_texts.len());
    for (frontmatter_text, block_line) in frontmatter_texts {
        let parsed =
            crate::yaml_events::parse_at(frontmatter_text, Policy::FRONTMATTER, block_line)
                .map_err(|error| {
                    let duplicate = matches!(
                        error.kind,
                        crate::yaml_events::YamlErrorKind::DuplicateKey(_)
                    );
                    let message = if duplicate {
                        sc_error::fill(FAILED_TO_PARSE_2, &[&block_line])
                    } else {
                        FRONTMATTER_PARSE_MESSAGE.to_owned()
                    };
                    let at = SourceLocation {
                        line: error.line,
                        column: error.column,
                    };
                    frontmatter_error(message, error, at)
                })?;
        let mut unknown_keys = Vec::new();
        let raw = RawFrontmatter::from_yaml(parsed, &mut unknown_keys)?.unwrap_or_default();
        let mut frontmatter = super::normalizer::normalize_frontmatter(raw)?;
        if passes.is_empty() {
            for key in &unknown_keys {
                frontmatter.diagnostics.push(Diagnostic::new(
                    DiagnosticSeverity::Warning,
                    crate::codes::WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY,
                    crate::codes::warn_config_unknown_frontmatter_key(key).message(),
                ));
            }
        }
        passes.push(frontmatter);
    }

    super::normalizer::validate_explicit_pass_numbers(&passes)?;

    Ok(ParsedTemplate {
        passes,
        body: body.to_owned(),
    })
}

pub(crate) fn required_variable_location(
    input: &str,
    name: &VariableName,
) -> Option<(usize, usize)> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let parsed = parse_template_document(input).ok()?;
    let (blocks, _) = split_frontmatter(input).ok()??;
    for ((text, first_line), header) in blocks.into_iter().zip(parsed.passes()) {
        if header.required_variables().contains(name)
            && let Ok(Some(value)) =
                crate::yaml_events::parse_at(text, Policy::FRONTMATTER, first_line)
            && let Some(at) = required_item(&value, name.as_str())
        {
            return Some((at.line, at.column));
        }
    }
    None
}

/// Locate `item` in a `required_variables` list at any depth; sibling lists never match.
fn required_item(value: &Yaml, item: &str) -> Option<crate::yaml_events::SourceLocation> {
    match value {
        Yaml::Map(entries, _) => entries.iter().find_map(|(key, value)| match (key, value) {
            (Yaml::Scalar(key, Resolved::Str, _), Yaml::Seq(items, _))
                if key == "required_variables" =>
            {
                items.iter().find_map(|entry| scalar_text(entry, item))
            }
            _ => required_item(value, item),
        }),
        Yaml::Seq(items, _) => items.iter().find_map(|entry| required_item(entry, item)),
        Yaml::Tagged(_, value, _) => required_item(value, item),
        Yaml::Scalar(..) => None,
    }
}

fn scalar_text(value: &Yaml, item: &str) -> Option<crate::yaml_events::SourceLocation> {
    match value {
        Yaml::Scalar(text, _, at) if text == item => Some(*at),
        Yaml::Tagged(_, value, _) => scalar_text(value, item),
        _ => None,
    }
}

type FrontmatterSplit<'a> = (Vec<(&'a str, usize)>, &'a str);

fn split_frontmatter(input: &str) -> Result<Option<FrontmatterSplit<'_>>, ComposeError> {
    let mut cursor = 0usize;
    let mut headers = Vec::new();

    while let Some(open_len) = opening_delimiter_len(input, cursor) {
        let content_start = cursor + open_len;
        let mut line_cursor = content_start;
        let mut closing = None;

        while line_cursor < input.len() {
            let line_end = next_line_end(input, line_cursor);
            let line = &input[line_cursor..line_end];
            let trimmed = line.trim_end_matches(['\n', '\r']);
            if matches!(trimmed, "---" | "...") {
                closing = Some((line_cursor, line_end));
                break;
            }
            line_cursor = line_end;
        }

        let Some((content_end, after_close)) = closing else {
            return Err(crate::codes::err_config_parse(
                "frontmatter block started with `---` but no closing delimiter was found",
            )
            .with_recovery_hint(RecoveryHint::new(
                RecoveryHintKind::ReviewConfiguration {
                    key: "frontmatter".to_owned(),
                },
            )));
        };

        // A rendered document can legitimately begin with its own `---` block
        // immediately after the sc-compose config block. Once that candidate
        // contains Jinja syntax, it is template body rather than another YAML
        // config pass. Preserve the existing stacked-header behavior for
        // candidates that contain plain YAML (including empty headers).
        let candidate = &input[content_start..content_end];
        if !headers.is_empty()
            && (contains_jinja_syntax(candidate) || !is_recognized_frontmatter(candidate))
        {
            break;
        }

        let block_line = input[..content_start]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count()
            + 1;
        headers.push((candidate, block_line));
        cursor = after_close;
    }

    if headers.is_empty() {
        Ok(None)
    } else {
        Ok(Some((headers, &input[cursor..])))
    }
}

fn contains_jinja_syntax(content: &str) -> bool {
    content.contains("{{") || content.contains("{%") || content.contains("{#")
}

fn is_recognized_frontmatter(content: &str) -> bool {
    if content.trim().is_empty() {
        return true;
    }

    // Read just the root keys here: a duplicate nested key must not make a
    // genuine stacked configuration block look like rendered YAML body.
    let Ok(Some(Yaml::Map(entries, _))) =
        crate::yaml_events::parse(content, Policy::FRONTMATTER_ROOT_KEYS)
    else {
        return false;
    };
    entries.iter().all(|(key, _)| {
        let Yaml::Scalar(key, Resolved::Str, _) = key else {
            return false;
        };
        is_recognized_key(key)
    })
}

fn is_recognized_key(key: &str) -> bool {
    matches!(
        key,
        "pass"
            | "required_variables"
            | "variables"
            | "defaults"
            | "input_defaults"
            | "metadata"
            | "json_escape_mode"
    )
}

fn opening_delimiter_len(input: &str, cursor: usize) -> Option<usize> {
    let remainder = input.get(cursor..)?;
    let suffix = remainder.strip_prefix("---")?;
    let horizontal_whitespace_len = suffix
        .bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .count();
    let after_horizontal_whitespace = &suffix[horizontal_whitespace_len..];

    if after_horizontal_whitespace.starts_with("\r\n") {
        Some(3 + horizontal_whitespace_len + 2)
    } else if after_horizontal_whitespace.starts_with('\n') {
        Some(3 + horizontal_whitespace_len + 1)
    } else if after_horizontal_whitespace.is_empty() {
        Some(3 + horizontal_whitespace_len)
    } else {
        None
    }
}

fn next_line_end(input: &str, cursor: usize) -> usize {
    match input[cursor..].find('\n') {
        Some(offset) => cursor + offset + 1,
        None => input.len(),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::{opening_delimiter_len, parse_template_document};

    #[test]
    fn opening_delimiter_without_trailing_whitespace_is_unchanged() {
        assert_eq!(opening_delimiter_len("---\nbody", 0), Some(4));
        assert_eq!(opening_delimiter_len("---\r\nbody", 0), Some(5));
        assert_eq!(opening_delimiter_len("---", 0), Some(3));
    }

    #[test]
    fn opening_delimiter_accepts_trailing_spaces() {
        assert_eq!(opening_delimiter_len("---   \nbody", 0), Some(7));
        assert_eq!(opening_delimiter_len("---   \r\nbody", 0), Some(8));
        assert_eq!(opening_delimiter_len("---   ", 0), Some(6));

        let parsed =
            parse_template_document("---   \nrequired_variables:\n  - name\n---\nbody").unwrap();
        assert_eq!(parsed.passes().len(), 1);
    }

    #[test]
    fn opening_delimiter_accepts_trailing_tabs() {
        assert_eq!(opening_delimiter_len("---\t\nbody", 0), Some(5));
        assert_eq!(opening_delimiter_len("---\t\r\nbody", 0), Some(6));

        let parsed = parse_template_document("---\t\nmetadata: {}\n---\nbody").unwrap();
        assert_eq!(parsed.passes().len(), 1);
    }

    #[test]
    fn closing_delimiter_with_trailing_whitespace_still_fails() {
        let error = parse_template_document("---\nmetadata: {}\n--- \nbody").unwrap_err();

        assert_eq!(error.code(), crate::codes::ERR_CONFIG_PARSE);
    }

    #[test]
    fn malformed_frontmatter_preserves_yaml_error_source() {
        let error = parse_template_document("---\ndefaults: [\n---\nbody").unwrap_err();

        let source = error.source().expect("YAML parser source error");
        assert!(
            source
                .downcast_ref::<crate::yaml_events::YamlError>()
                .is_some()
        );
    }
}

#[cfg(test)]
mod unknown_key_tests {
    use super::parse_template_document;

    #[test]
    fn unknown_first_block_keys_warn_once_each_and_keep_the_body() {
        let parsed = parse_template_document("---\nexamples: [{name: Ada}]\ncustom: true\nmetadata: {nested: {examples: []}}\n---\nHello\n").unwrap();
        let diagnostics = parsed.frontmatter().unwrap().diagnostics();
        assert_eq!(diagnostics.len(), 2);
        for diagnostic in diagnostics {
            assert_eq!(diagnostic.severity, crate::DiagnosticSeverity::Warning);
        }
        assert_eq!(parsed.body(), "Hello\n");
    }

    #[test]
    fn known_keys_and_later_body_blocks_never_warn() {
        let body = "---\nexamples: []\n---\nHello\n";
        let source = format!(
            "---\npass: 1\nrequired_variables: []\nvariables: {{}}\ndefaults: {{}}\nmetadata: {{examples: []}}\njson_escape_mode: auto\n---\n{body}"
        );
        let parsed = parse_template_document(&source).unwrap();
        assert_eq!(parsed.passes().len(), 1);
        assert!(parsed.frontmatter().unwrap().diagnostics().is_empty());
        assert_eq!(parsed.body(), body);
        let parsed = parse_template_document("---\ninput_defaults: {}\n---\nHello").unwrap();
        assert!(parsed.frontmatter().unwrap().diagnostics().is_empty());
        let parsed = parse_template_document("Hello\n").unwrap();
        assert!(parsed.passes().is_empty());
        assert_eq!(parsed.body(), "Hello\n");
    }
}

#[cfg(test)]
mod declaration_location_tests {
    use super::{parse_template_document, required_variable_location};
    use std::error::Error as _;

    fn location(source: &str, name: &str) -> Option<(usize, usize)> {
        required_variable_location(source, &crate::VariableName::new(name).unwrap())
    }

    #[test]
    fn syntax_error_fields_use_file_line_and_column() {
        let error = parse_template_document("---\npass: 1\nmetadata: [}\n---\nbody").unwrap_err();
        let native = error
            .source()
            .unwrap()
            .downcast_ref::<crate::yaml_events::YamlError>()
            .unwrap();
        assert_eq!(native.line, 3);
        assert_eq!(native.column, 12);
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(document["details"]["line"], native.line);
        assert_eq!(document["details"]["column"], native.column);
    }

    #[test]
    fn wrong_type_error_fields_use_file_line_and_column() {
        let error = parse_template_document("---\npass: nope\n---\nbody").unwrap_err();
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(document["details"]["line"], 2);
        assert_eq!(document["details"]["column"], 7);
    }

    #[test]
    fn second_stacked_header_error_fields_use_file_line() {
        let error =
            parse_template_document("---\npass: 1\n---\n---\npass: nope\n---\nbody").unwrap_err();
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(document["details"]["line"], 5);
        assert_eq!(document["details"]["column"], 7);
    }

    #[test]
    fn frontmatter_errors_name_file_lines() {
        for (source, line) in [
            ("---\ndefaults:\n  a: .inf\n---\nbody", 3),
            ("---\nmetadata:\n  a: [1,\n  b: }\n---\nbody", 4),
            ("---\npass: 1\n---\n---\ndefaults:\n  a: .inf\n---\nbody", 6),
        ] {
            let error = parse_template_document(source).unwrap_err();
            let cause = error
                .source()
                .map_or_else(|| error.message().to_owned(), ToString::to_string);
            assert!(cause.contains(&format!("line {line}, column")), "{cause}");
        }
    }

    #[test]
    fn bom_preserves_required_variable_file_location() {
        assert_eq!(
            location(
                "\u{feff}---\nrequired_variables: [missing]\n---\n",
                "missing"
            ),
            Some((2, 22))
        );
    }

    #[test]
    fn real_header_error_keeps_native_location_and_never_leaks_the_sentinel() {
        let source = "---\nrequired_variables: [missing]\ndefaults: [}\n---\n{{ missing }}";
        let name = crate::VariableName::new("missing").unwrap();
        assert!(required_variable_location(source, &name).is_none());
        let error = parse_template_document(source).unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_PARSE);
        let native = error
            .source()
            .unwrap()
            .downcast_ref::<crate::yaml_events::YamlError>()
            .unwrap();
        assert_eq!((native.line, native.column), (3, 12));
    }

    #[test]
    fn sequence_item_location_keeps_nested_key_matching() {
        let source = "---\nmetadata:\n  required_variables:\n    - nested_name\nrequired_variables: [nested_name]\n---\n";
        assert_eq!(location(source, "nested_name"), Some((4, 7)));
    }

    #[test]
    fn sibling_lists_never_give_the_location() {
        let cases = [
            (
                "---\nexamples: [a]\nrequired_variables: [a]\n---\n",
                (3, 22),
            ),
            (
                "---\nrequired_variables: [b]\nexamples: [a]\nrequired_variables_x: [a]\n---\n",
                (0, 0),
            ),
            (
                "---\nrequired_variables: [a]\nexamples: [a]\n---\n",
                (2, 22),
            ),
            (
                "---\nvariables:\n  a: {required: false}\nrequired_variables: [a]\n---\n",
                (4, 22),
            ),
            (
                "---\nrequired_variables: [a]\nvariables:\n  a: {required: false}\n---\n",
                (2, 22),
            ),
        ];
        for (source, expected) in cases {
            let expected = (expected != (0, 0)).then_some(expected);
            assert_eq!(location(source, "a"), expected, "{source}");
        }
    }

    #[test]
    fn name_required_only_by_variables_has_no_list_location() {
        for source in [
            "---\nvariables:\n  a: {required: true}\n---\n{{ a }}",
            "---\nrequired_variables: []\nvariables:\n  a: {required: true}\n---\n{{ a }}",
        ] {
            assert_eq!(location(source, "a"), None, "{source}");
        }
    }
}

#[cfg(test)]
mod shape_error_tests {
    use super::parse_template_document;
    use std::error::Error as _;

    #[test]
    fn nested_metadata_accepts_null_key() {
        let parsed = parse_template_document("---\nmetadata: {a: {~: 1}}\n---\nbody").unwrap();
        let metadata = parsed.frontmatter().unwrap().metadata();
        assert_eq!(
            serde_json::to_value(metadata).unwrap(),
            serde_json::json!({"a": {"null": 1}})
        );
    }

    #[test]
    fn nested_metadata_accepts_complex_key() {
        let parsed = parse_template_document("---\nmetadata: {a: {? [x] : 1}}\n---\nbody").unwrap();
        let metadata = parsed.frontmatter().unwrap().metadata();
        assert_eq!(
            serde_json::to_value(metadata).unwrap(),
            serde_json::json!({"a": {"[\"x\"]": 1}})
        );
    }

    #[test]
    fn custom_tagged_defaults_mapping_is_accepted() {
        let parsed = parse_template_document("---\ndefaults: !custom {a: 1}\n---\nbody").unwrap();
        let defaults = parsed.frontmatter().unwrap().defaults();
        assert_eq!(
            serde_json::to_value(defaults).unwrap(),
            serde_json::json!({"a": 1})
        );
    }

    #[test]
    fn every_shape_error_cause_names_the_key_and_position() {
        let cases = [
            ("- 1", "frontmatter must be a mapping at line 2, column 1"),
            (
                "pass: x",
                "pass must be an integer from 0 to 255 at line 2, column 7",
            ),
            (
                "pass: 300",
                "pass must be an integer from 0 to 255 at line 2, column 7",
            ),
            (
                "required_variables: 3",
                "required_variables must be a list of strings at line 2, column 21",
            ),
            (
                "required_variables: [[a]]",
                "required_variables must be a list of strings at line 2, column 22",
            ),
            (
                "variables: 3",
                "variables must be a mapping at line 2, column 12",
            ),
            (
                "variables: {[k]: {}}",
                "variables keys must be strings at line 2, column 13",
            ),
            (
                "variables: {a: 1}",
                "variables.a must be a mapping at line 2, column 16",
            ),
            (
                "variables: {a: {required: 1}}",
                "variables.a.required must be a boolean at line 2, column 27",
            ),
            (
                "defaults: [1]",
                "defaults must be a mapping at line 2, column 11",
            ),
            (
                "defaults: {[k]: 1}",
                "defaults keys must be strings at line 2, column 12",
            ),
            (
                "input_defaults: 1",
                "input_defaults must be a mapping at line 2, column 17",
            ),
            (
                "metadata: 1",
                "metadata must be a mapping at line 2, column 11",
            ),
            (
                "metadata: {[k]: 1}",
                "metadata keys must be strings at line 2, column 12",
            ),
            (
                "json_escape_mode: x",
                "json_escape_mode must be `legacy` or `auto` at line 2, column 19",
            ),
            (
                "metadata: {}\njson_escape_mode: [auto]",
                "json_escape_mode must be `legacy` or `auto` at line 3, column 19",
            ),
        ];
        for (block, cause) in cases {
            let error = parse_template_document(&format!("---\n{block}\n---\nbody")).unwrap_err();
            assert_eq!(error.code(), crate::codes::ERR_CONFIG_PARSE, "{block}");
            assert_eq!(
                error.message(),
                "failed to parse YAML frontmatter",
                "{block}"
            );
            assert_eq!(error.source().unwrap().to_string(), cause, "{block}");
        }
    }
}
