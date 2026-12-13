//! Frontmatter delimiter scanning and stacked-header parsing.

use crate::diagnostics::{Diagnostic, DiagnosticCode, DiagnosticSeverity};
use crate::error::{ComposeError, ConfigError, RecoveryHint, RecoveryHintKind};

use super::model::{ParsedTemplate, RawFrontmatter};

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
        if let Err(error) =
            serde_yaml::from_str::<super::duplicates::CheckedValue>(frontmatter_text)
        {
            // Value decoding detects duplicate keys even in unknown fields. Other
            // parse errors retain the established typed frontmatter diagnostic.
            if error.to_string().contains("duplicate entry") {
                return Err(ConfigError::new(
                    DiagnosticCode::ErrConfigParse,
                    format!("failed to parse YAML frontmatter block starting at line {block_line}: {error}"),
                )
                .with_source(error)
                .into());
            }
        }
        let raw = serde_yaml::from_str::<RawFrontmatter>(frontmatter_text).map_err(|error| {
            ConfigError::new(
                DiagnosticCode::ErrConfigParse,
                "failed to parse YAML frontmatter",
            )
            .with_source(error)
            .with_recovery_hint(RecoveryHint::new(
                RecoveryHintKind::ReviewConfiguration {
                    key: "frontmatter".to_owned(),
                },
            ))
        })?;
        let mut frontmatter = super::normalizer::normalize_frontmatter(raw)?;
        if passes.is_empty() {
            frontmatter
                .diagnostics
                .extend(unknown_key_diagnostics(frontmatter_text));
        }
        passes.push(frontmatter);
    }

    super::normalizer::validate_explicit_pass_numbers(&passes)?;

    Ok(ParsedTemplate {
        passes,
        body: body.to_owned(),
    })
}

/// Locate a required declaration inside the parser's recognized header stack.
pub(crate) fn required_variable_location(input: &str, variable: &str) -> Option<(usize, usize)> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let (headers, _) = split_frontmatter(input).ok()??;
    for (header, block_line) in headers {
        let raw: RawFrontmatter = serde_yaml::from_str(header).ok()?;
        if !raw
            .required_variables
            .value
            .iter()
            .any(|name| name == variable)
        {
            if raw
                .variables
                .value
                .get(variable)
                .is_some_and(|declaration| declaration.required)
            {
                let (line, column) = declaration_key_line(header, "variables")?;
                return Some((block_line + line, column));
            }
            continue;
        }
        let declaration = declaration_key_line(header, "required_variables");
        if let Some((key_line, column)) = declaration {
            let key_indent = header.lines().nth(key_line)?.len()
                - header.lines().nth(key_line)?.trim_start().len();
            for (index, line) in header.lines().enumerate().skip(key_line + 1) {
                let trimmed = line.trim();
                if let Some(item) = trimmed.strip_prefix("- ") {
                    if serde_yaml::from_str::<String>(item).ok().as_deref() == Some(variable) {
                        return Some((
                            block_line + index,
                            line.find(variable).map_or(column, |offset| offset + 1),
                        ));
                    }
                } else if !trimmed.is_empty()
                    && !trimmed.starts_with('#')
                    && line.len() - line.trim_start().len() <= key_indent
                {
                    break;
                }
            }
            return Some((block_line + key_line, column));
        }
    }
    None
}

fn declaration_key_line(header: &str, key: &str) -> Option<(usize, usize)> {
    let indentation = header
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .map(|line| line.len() - line.trim_start().len())
        .min()?;
    header.lines().enumerate().find_map(|(index, line)| {
        if line.len() - line.trim_start().len() != indentation {
            return None;
        }
        let mapping_key = serde_yaml::from_str::<serde_yaml::Value>(line)
            .ok()
            .and_then(|value| {
                value.as_mapping().map(|mapping| {
                    mapping
                        .keys()
                        .any(|candidate| candidate.as_str() == Some(key))
                })
            })
            .unwrap_or(false);
        let block_key = line.split_once(':').is_some_and(|(candidate, _)| {
            serde_yaml::from_str::<String>(candidate).ok().as_deref() == Some(key)
        });
        (mapping_key || block_key).then(|| (index, line.find(key).map_or(1, |offset| offset + 1)))
    })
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
            return Err(ConfigError::new(
                DiagnosticCode::ErrConfigParse,
                "frontmatter block started with `---` but no closing delimiter was found",
            )
            .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
                key: "frontmatter".to_owned(),
            }))
            .into());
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
    let Ok(HeaderKeys(keys)) = serde_yaml::from_str::<HeaderKeys>(content) else {
        return false;
    };
    keys.iter().all(|key| {
        let serde_yaml::Value::String(key) = key else {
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

fn unknown_key_diagnostics(content: &str) -> Vec<Diagnostic> {
    // Normalization has already validated the header. Empty/null headers have
    // no mapping keys and retain their existing no-diagnostic behavior.
    let Ok(HeaderKeys(keys)) = serde_yaml::from_str::<HeaderKeys>(content) else {
        return Vec::new();
    };
    keys.iter()
        .filter_map(|key| {
            let serde_yaml::Value::String(key) = key else {
                return None;
            };
            (!is_recognized_key(key)).then(|| Diagnostic::new(
            DiagnosticSeverity::Warning,
            DiagnosticCode::WarnConfigUnknownFrontmatterKey,
            format!("unknown frontmatter key `{key}` is ignored; put custom data under `metadata`"),
        ))
        })
        .collect()
}

struct HeaderKeys(Vec<serde_yaml::Value>);

impl<'de> serde::Deserialize<'de> for HeaderKeys {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeysVisitor;
        impl<'de> serde::de::Visitor<'de> for KeysVisitor {
            type Value = HeaderKeys;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a frontmatter mapping")
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Self::Value, M::Error> {
                let mut keys = Vec::new();
                while let Some(key) = map.next_key::<serde_yaml::Value>()? {
                    map.next_value::<serde::de::IgnoredAny>()?;
                    keys.push(key);
                }
                Ok(HeaderKeys(keys))
            }
        }
        deserializer.deserialize_map(KeysVisitor)
    }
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

        assert!(error.to_string().contains("no closing delimiter was found"));
    }

    #[test]
    fn malformed_frontmatter_preserves_yaml_error_source() {
        let error = parse_template_document("---\ndefaults: [\n---\nbody").unwrap_err();

        let source = error.source().expect("serde_yaml source error");
        assert!(source.downcast_ref::<serde_yaml::Error>().is_some());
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
        for (diagnostic, key) in diagnostics.iter().zip(["examples", "custom"]) {
            assert_eq!(diagnostic.severity, crate::DiagnosticSeverity::Warning);
            assert!(diagnostic.message.contains(key), "{diagnostic:?}");
            assert!(diagnostic.message.contains("metadata"), "{diagnostic:?}");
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
mod stacked_duplicate_tests {
    use super::parse_template_document;

    #[test]
    fn stacked_nested_duplicate_keys_retain_typed_parse_error() {
        let source = "---\npass: 1\n---\n---\nmetadata: {nested: {key: 1, key: 2}}\n---\nbody";
        let error = parse_template_document(source).unwrap_err();
        assert_eq!(error.code(), Some(crate::DiagnosticCode::ErrConfigParse));
        assert!(error.to_string().contains("duplicate entry"), "{error}");
        assert!(error.to_string().contains("line 5"), "{error}");
    }
}
