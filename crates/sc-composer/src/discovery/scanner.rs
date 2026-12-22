use crate::template_scanner::{find_closing_delimiter, quoted_string_end};

#[derive(Clone, Copy)]
pub(super) enum Delimiter {
    Expression,
    Statement,
}

/// Walk the tags of `text`, calling `visit` for each expression or statement.
///
/// `skip_nonrendering` skips Jinja comments and literal raw-block bodies. The
/// argument-only scan enables it; compatibility discovery keeps the v1.7.0
/// behavior of reporting tokens inside them (FR-24.2).
pub(super) fn walk_template<F>(
    text: &str,
    expression_delimiters: &(&str, &str),
    skip_nonrendering: bool,
    mut visit: F,
) where
    F: FnMut(Delimiter, &str) -> bool,
{
    let mut cursor = text;
    while let Some((delimiter, start)) = next_delimiter(cursor, expression_delimiters) {
        // A comment renders nothing, so nothing inside it is a reference.
        if let Some(comment) = cursor
            .find("{#")
            .filter(|comment| skip_nonrendering && *comment < start)
        {
            let Some(end) = cursor[comment + 2..].find("#}") else {
                break;
            };
            cursor = &cursor[comment + 2 + end + 2..];
            continue;
        }
        let start_delimiter = match delimiter {
            Delimiter::Expression => expression_delimiters.0,
            Delimiter::Statement => "{%",
        };
        let end_delimiter = match delimiter {
            Delimiter::Expression => expression_delimiters.1,
            Delimiter::Statement => "%}",
        };
        let after_start = &cursor[start + start_delimiter.len()..];
        let end = find_closing_delimiter(
            after_start,
            end_delimiter,
            matches!(delimiter, Delimiter::Expression),
        );
        let Some(end) = end else { break };
        let raw_content = &after_start[..end];
        let without_leading_marker = raw_content
            .strip_prefix('-')
            .or_else(|| raw_content.strip_prefix('+'))
            .unwrap_or(raw_content);
        let without_markers = without_leading_marker
            .strip_suffix('-')
            .or_else(|| without_leading_marker.strip_suffix('+'))
            .unwrap_or(without_leading_marker);
        let expression = without_markers.trim();
        cursor = &after_start[end + end_delimiter.len()..];
        // A raw block renders its body literally, so it holds no references.
        if skip_nonrendering && matches!(delimiter, Delimiter::Statement) && expression == "raw" {
            let Some(body_end) = crate::template_scanner::raw_block_end(cursor, 0) else {
                break;
            };
            cursor = &cursor[body_end..];
            continue;
        }
        if visit(delimiter, expression) {
            break;
        }
    }
}

fn next_delimiter(text: &str, expression_delimiters: &(&str, &str)) -> Option<(Delimiter, usize)> {
    match (
        find_exact_delimiter(text, expression_delimiters.0),
        text.find("{%"),
    ) {
        (Some(expression), Some(statement)) if expression <= statement => {
            Some((Delimiter::Expression, expression))
        }
        (Some(_) | None, Some(statement)) => Some((Delimiter::Statement, statement)),
        (Some(expression), None) => Some((Delimiter::Expression, expression)),
        (None, None) => None,
    }
}

fn find_exact_delimiter(text: &str, delimiter: &str) -> Option<usize> {
    let repeated_byte = delimiter.as_bytes().first().copied()?;
    let mut cursor = 0usize;
    while cursor < text.len() {
        let found = text[cursor..].find(delimiter)?;
        let absolute = cursor + found;
        let after = absolute + delimiter.len();
        if text
            .as_bytes()
            .get(after)
            .is_some_and(|byte| *byte == repeated_byte)
        {
            // With normal double-brace syntax, `{{{"key": value}` starts a
            // variable expression followed by a dictionary literal.  Keep
            // the leftmost opening delimiter when that third brace clearly
            // starts a quoted dictionary key; otherwise a longer brace run
            // belongs to a higher-brace pass.
            if delimiter == "{{" && starts_quoted_dictionary_key(&text[after + 1..]) {
                return Some(absolute);
            }
            cursor = after;
            continue;
        }
        return Some(absolute);
    }
    None
}

fn starts_quoted_dictionary_key(text: &str) -> bool {
    let text = text.trim_start();
    let Some(_) = text
        .chars()
        .next()
        .filter(|character| matches!(character, '\'' | '\"'))
    else {
        return false;
    };
    quoted_string_end(text).is_some_and(|end| text[end..].trim_start().starts_with(':'))
}

#[cfg(test)]
mod lexer_contract_tests {
    type DiscoveryCase<'a> = (&'a str, (&'a str, &'a str), bool, &'a [(bool, &'a str)]);

    #[test]
    fn discovery_tag_iterator_pins_literal_regions_delimiters_and_closing_rules() {
        let cases: &[DiscoveryCase<'_>] = &[
            (
                "{# {{ hidden }} {% set ignored = 0 %} #}{{ visible }}{% set tail = 1 %}",
                ("{{", "}}"),
                true,
                &[(false, "visible"), (true, "set tail = 1")],
            ),
            (
                "{# {{ hidden }} {% set ignored = 0 %} #}{{ visible }}{% set tail = 1 %}",
                ("{{", "}}"),
                false,
                &[
                    (false, "hidden"),
                    (true, "set ignored = 0"),
                    (false, "visible"),
                    (true, "set tail = 1"),
                ],
            ),
            (
                "{% raw %}{{ hidden }}{% set ignored = 0 %}{% endraw %}{{ visible }}{% set tail = 1 %}",
                ("{{", "}}"),
                true,
                &[(false, "visible"), (true, "set tail = 1")],
            ),
            (
                "{% raw %}{{ hidden }}{% set ignored = 0 %}{% endraw %}{{ visible }}{% set tail = 1 %}",
                ("{{", "}}"),
                false,
                &[
                    (true, "raw"),
                    (false, "hidden"),
                    (true, "set ignored = 0"),
                    (true, "endraw"),
                    (false, "visible"),
                    (true, "set tail = 1"),
                ],
            ),
            ("{{ broken {% set tail = 1 %}", ("{{", "}}"), true, &[]),
            ("{# unfinished {{ visible }}", ("{{", "}}"), true, &[]),
            (
                "{# unfinished {{ visible }}",
                ("{{", "}}"),
                false,
                &[(false, "visible")],
            ),
            (
                "[[ custom ]] {{ visible }} {% set tail = 1 %}",
                ("[[", "]]"),
                true,
                &[(false, "custom"), (true, "set tail = 1")],
            ),
            (
                "{{- value -}}{%+ set tail = 1 +%}",
                ("{{", "}}"),
                true,
                &[(false, "value"), (true, "set tail = 1")],
            ),
            (
                r#"{{ "}}" ~ value }}{% set marker = "%}" %}{% set tail = 1 %}"#,
                ("{{", "}}"),
                true,
                &[
                    (false, r#""}}" ~ value"#),
                    (true, r#"set marker = "%}""#),
                    (true, "set tail = 1"),
                ],
            ),
            (
                "{{{ hidden }}} {{ visible }}",
                ("{{", "}}"),
                true,
                &[(false, "visible")],
            ),
        ];
        for (source, delimiters, skip, expected) in cases {
            let mut actual = Vec::new();
            super::walk_template(source, delimiters, *skip, |kind, body| {
                actual.push((matches!(kind, super::Delimiter::Statement), body.to_owned()));
                false
            });
            let expected: Vec<_> = expected
                .iter()
                .map(|(statement, body)| (*statement, (*body).to_owned()))
                .collect();
            assert_eq!(actual, expected, "source={source:?}, skip={skip}");
        }
    }
}
