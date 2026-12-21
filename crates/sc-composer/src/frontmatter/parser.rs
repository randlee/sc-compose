//! Frontmatter delimiter scanning and stacked-header parsing.

use crate::VariableName;
use crate::details::ErrorExt;
use crate::diagnostics::{Diagnostic, DiagnosticSeverity};
use crate::error::{ComposeError, RecoveryHint, RecoveryHintKind};
use crate::messages::FAILED_TO_PARSE_2;
use saphyr_parser::{Event, Parser};

use super::model::{ParsedTemplate, RawFrontmatter};
use crate::yaml_events::{Policy, Resolved, Yaml};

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
            crate::yaml_events::parse(frontmatter_text, Policy::FRONTMATTER).map_err(|error| {
                let duplicate = matches!(
                    error.kind,
                    crate::yaml_events::YamlErrorKind::DuplicateKey(_)
                );
                let message = if duplicate {
                    sc_error::fill(FAILED_TO_PARSE_2, &[&block_line])
                } else {
                    "failed to parse YAML frontmatter".to_owned()
                };
                crate::codes::err_config_parse(message)
                    .with_source(error)
                    .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
                        key: "frontmatter".to_owned(),
                    }))
            })?;
        let unknown = root_unknown_keys(parsed.as_ref());
        let raw = RawFrontmatter::from_yaml(parsed)?.unwrap_or_default();
        let mut frontmatter = super::normalizer::normalize_frontmatter(raw)?;
        if passes.is_empty() {
            frontmatter.diagnostics.extend(unknown);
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
    let parsed = parse_template_document(input).ok()?;
    let (blocks, _) = split_frontmatter(input).ok()??;
    for ((text, first_line), header) in blocks.into_iter().zip(parsed.passes()) {
        if header.required_variables().contains(name)
            && let Some((line, column)) =
                sequence_item_position(text, "required_variables", name.as_str())
        {
            return Some((first_line + line - 1, column));
        }
    }
    None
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

fn root_unknown_keys(value: Option<&Yaml>) -> Vec<Diagnostic> {
    let Some(Yaml::Map(entries, _)) = value else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|(key, _)| {
            let Yaml::Scalar(key, Resolved::Str, _) = key else {
                return None;
            };
            (!is_recognized_key(key)).then(|| {
                Diagnostic::new(
                    DiagnosticSeverity::Warning,
                    crate::codes::WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY,
                    crate::codes::warn_config_unknown_frontmatter_key(key).message(),
                )
            })
        })
        .collect()
}

fn sequence_item_position(text: &str, root_key: &str, item: &str) -> Option<(usize, usize)> {
    enum Container {
        Mapping {
            expecting_key: bool,
            key: Option<String>,
        },
        Sequence,
    }

    let mut stack = Vec::new();
    let mut target_sequence_depth = None;
    for event in Parser::new_from_str(text) {
        let (event, span) = event.ok()?;
        if target_sequence_depth == Some(stack.len())
            && let Event::Scalar(value, _, _, _) = &event
            && value == item
        {
            return Some((span.start.line(), span.start.col() + 1));
        }

        match event {
            Event::Scalar(value, _, _, _) => {
                if let Some(Container::Mapping { expecting_key, key }) = stack.last_mut() {
                    if *expecting_key {
                        *key = Some(value.into_owned());
                        *expecting_key = false;
                    } else {
                        *key = None;
                        *expecting_key = true;
                    }
                }
            }
            Event::SequenceStart(_, _) => {
                let is_target = match stack.last_mut() {
                    Some(Container::Mapping { expecting_key, key }) if !*expecting_key => {
                        let is_target = key.as_deref() == Some(root_key);
                        *key = None;
                        *expecting_key = true;
                        is_target
                    }
                    _ => false,
                };
                stack.push(Container::Sequence);
                if is_target {
                    target_sequence_depth = Some(stack.len());
                }
            }
            Event::MappingStart(_, _) => {
                if let Some(Container::Mapping { expecting_key, key }) = stack.last_mut()
                    && !*expecting_key
                {
                    *key = None;
                    *expecting_key = true;
                }
                stack.push(Container::Mapping {
                    expecting_key: true,
                    key: None,
                });
            }
            Event::SequenceEnd | Event::MappingEnd => {
                stack.pop()?;
            }
            _ => {}
        }
    }
    None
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
    use super::{parse_template_document, required_variable_location, sequence_item_position};
    use std::error::Error as _;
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
        assert_eq!((native.line, native.column), (2, 12));
    }

    #[test]
    fn sequence_item_location_keeps_nested_key_matching() {
        let source = "metadata:\n  required_variables:\n    - nested_name\n";
        assert_eq!(
            sequence_item_position(source, "required_variables", "nested_name"),
            Some((3, 7))
        );
    }
}
