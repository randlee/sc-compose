//! Shared lexical scanning for Jinja variable expressions.

/// Byte offsets delimiting one Jinja variable expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JinjaVariableExpressionSpan {
    /// Byte offset of the opening `{{` delimiter.
    pub open: usize,
    /// Byte offset immediately after the opening delimiter.
    pub expression_start: usize,
    /// Byte offset immediately before the closing `}}` delimiter.
    pub close: usize,
}

/// Find the next Jinja variable expression in `source`.
///
/// Jinja comments and raw blocks are skipped. This intentionally remains a
/// conservative lexical scan; expression semantics belong to the renderer.
///
/// An unterminated comment, statement, raw block, or variable expression ends
/// the scan without returning a partial match.
#[must_use]
pub fn next_jinja_variable_expression(
    source: &str,
    mut search_start: usize,
) -> Option<JinjaVariableExpressionSpan> {
    while search_start < source.len() {
        let (next, tag) = next_tag(source, search_start)?;

        if tag == COMMENT_TAG {
            let end = source[next + 2..].find("#}")?;
            search_start = next + 2 + end + 2;
            continue;
        }

        if tag == STATEMENT_TAG {
            let end = source[next + 2..].find("%}")?;
            let statement_text = statement_name(&source[next + 2..next + 2 + end]);
            if statement_text == "raw" {
                search_start = raw_block_end(source, next + 2 + end + 2)?;
            } else {
                search_start = next + 2 + end + 2;
            }
            continue;
        }

        let expression_start = next + 2;
        let close = expression_start + source[expression_start..].find("}}")?;
        return Some(JinjaVariableExpressionSpan {
            open: next,
            expression_start,
            close,
        });
    }
    None
}

/// Byte offsets for an ordinary expression eligible for delimiter folding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoldableExpressionSpan {
    /// Byte offset of the opening delimiter.
    pub open: usize,
    /// Byte offset of the closing delimiter, or `None` when unterminated.
    pub close: Option<usize>,
}

/// Find the next ordinary expression outside comments, statements, raw blocks,
/// and triple-brace expressions. Unterminated tags stop the scan.
#[must_use]
pub fn next_foldable_expression(source: &str, mut offset: usize) -> Option<FoldableExpressionSpan> {
    if !source.is_char_boundary(offset) {
        return None;
    }
    while offset < source.len() {
        offset += source[offset..].find('{')?;
        let rest = &source[offset..];
        let end = if let Some(body) = rest.strip_prefix("{{{") {
            top_level_closing(body, "}}}").map(|end| 3 + end + 3)
        } else if let Some(body) = rest.strip_prefix("{#") {
            body.find("#}").map(|end| 2 + end + 2)
        } else if let Some(body) = rest.strip_prefix("{%") {
            let end = top_level_closing(body, "%}")? + 2;
            if statement_name(&rest[2..end]) == "raw" {
                raw_block_end(rest, end + 2)
            } else {
                Some(end + 2)
            }
        } else if rest.starts_with("{{") && !matches!(rest.as_bytes().get(2), Some(b'%' | b'#')) {
            return Some(FoldableExpressionSpan {
                open: offset,
                close: top_level_closing(&rest[2..], "}}").map(|end| offset + 2 + end),
            });
        } else {
            Some(1)
        };
        offset += end?;
    }
    None
}

fn top_level_closing(text: &str, delimiter: &str) -> Option<usize> {
    let mut quote = QuoteState::default();
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        if quote.consume(character) {
            continue;
        }
        if depth == 0 && text[index..].starts_with(delimiter) {
            return Some(index);
        }
        match character {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

const COMMENT_TAG: u8 = b'#';
const EXPRESSION_TAG: u8 = b'{';
const STATEMENT_TAG: u8 = b'%';

fn next_tag(source: &str, cursor: usize) -> Option<(usize, u8)> {
    let mut at = cursor;
    loop {
        at += source[at..].find('{')?;
        match source.as_bytes().get(at + 1) {
            Some(&tag @ (COMMENT_TAG | EXPRESSION_TAG | STATEMENT_TAG)) => return Some((at, tag)),
            _ => at += 1,
        }
    }
}

/// The literal text of `source`: everything outside comments, statements and expressions.
pub(crate) fn literal_text(source: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(source);
    std::iter::from_fn(move || {
        let text = rest?;
        let Some((at, tag)) = next_tag(text, 0) else {
            return rest.take();
        };
        let close = match tag {
            COMMENT_TAG => "#}",
            EXPRESSION_TAG => "}}",
            _ => "%}",
        };
        rest = text[at + 2..].split_once(close).map(|(_, after)| after);
        Some(&text[..at])
    })
}

/// Find the next statement outside comments, expressions, and raw blocks.
pub(crate) fn next_statement(source: &str, mut cursor: usize) -> Option<(usize, usize, &str)> {
    while cursor < source.len() {
        let (start, tag) = next_tag(source, cursor)?;
        let content_start = start + 2;
        match tag {
            COMMENT_TAG => cursor = content_start + source[content_start..].find("#}")? + 2,
            EXPRESSION_TAG => cursor = content_start + source[content_start..].find("}}")? + 2,
            _ => {
                let close =
                    content_start + find_closing_delimiter(&source[content_start..], "%}", false)?;
                let end = close + 2;
                let content = &source[content_start..close];
                if statement_name(content) == "raw" {
                    cursor = raw_block_end(source, end)?;
                } else {
                    return Some((start, end, content));
                }
            }
        }
    }
    None
}

#[derive(Default)]
pub(crate) struct QuoteState {
    quote: Option<char>,
    escaped: bool,
}

impl QuoteState {
    pub(crate) fn consume(&mut self, character: char) -> bool {
        if let Some(quote) = self.quote {
            if self.escaped {
                self.escaped = false;
            } else if character == '\\' {
                self.escaped = true;
            } else if character == quote {
                self.quote = None;
            }
            true
        } else if matches!(character, '\'' | '"') {
            self.quote = Some(character);
            true
        } else {
            false
        }
    }
}

pub(crate) fn find_closing_delimiter(text: &str, delimiter: &str, exact: bool) -> Option<usize> {
    let mut quote = QuoteState::default();
    let mut skip_until = 0;
    for (index, character) in text.char_indices() {
        if index < skip_until || quote.consume(character) {
            continue;
        }
        if text[index..].starts_with(delimiter) {
            if exact && text.as_bytes().get(index + delimiter.len()) == delimiter.as_bytes().first()
            {
                skip_until = index + delimiter.len();
            } else {
                return Some(index);
            }
        }
    }
    None
}

pub(crate) fn quoted_string_end(text: &str) -> Option<usize> {
    let mut quote = QuoteState::default();
    for (index, character) in text.char_indices() {
        quote.consume(character);
        if quote.quote.is_none() {
            return Some(index + character.len_utf8());
        }
    }
    None
}

fn top_level_separators(input: &str, separator: char) -> impl Iterator<Item = usize> + '_ {
    let mut quote = QuoteState::default();
    let mut depth = 0usize;
    input.char_indices().filter_map(move |(index, character)| {
        if quote.consume(character) {
            return None;
        }
        match character {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ if character == separator && depth == 0 => return Some(index),
            _ => {}
        }
        None
    })
}

pub(crate) fn split_top_level(input: &str, separator: char) -> Vec<&str> {
    let mut start = 0;
    top_level_separators(input, separator)
        .chain([input.len()])
        .map(|end| {
            let part = &input[start..end];
            start = end + separator.len_utf8();
            part
        })
        .collect()
}

pub(crate) fn split_top_level_once(input: &str, separator: char) -> Option<(&str, &str)> {
    let index = top_level_separators(input, separator).next()?;
    Some((&input[..index], &input[index + separator.len_utf8()..]))
}

fn statement_name(text: &str) -> &str {
    let text = text.strip_prefix(['-', '+']).unwrap_or(text);
    let text = text.strip_suffix(['-', '+']).unwrap_or(text);
    text.trim_matches(|c: char| c.is_ascii_whitespace())
}

pub(crate) fn raw_block_end(source: &str, mut offset: usize) -> Option<usize> {
    while let Some(relative) = source[offset..].find("{%") {
        let start = offset + relative + 2;
        let end = start + source[start..].find("%}")?;
        if statement_name(&source[start..end]) == "endraw" {
            return Some(end + 2);
        }
        offset = start;
    }
    None
}

pub(crate) struct QuotedPlaceholder<'a> {
    pub(crate) expression: &'a str,
    pub(crate) is_scalar: bool,
}

pub(crate) fn quoted_placeholder(
    source: &str,
    span: JinjaVariableExpressionSpan,
) -> Option<QuotedPlaceholder<'_>> {
    let before = source[..span.open]
        .chars()
        .rev()
        .find(|character| !character.is_whitespace());
    let after = source[span.close + 2..]
        .chars()
        .find(|character| !character.is_whitespace());
    let expression = source[span.expression_start..span.close].trim();
    if before != Some('"')
        || after != Some('"')
        || matches!(expression.chars().next(), Some('"' | '\''))
    {
        return None;
    }
    Some(QuotedPlaceholder {
        expression,
        is_scalar: is_scalar_expression(expression),
    })
}

pub(crate) fn quoted_placeholders(source: &str) -> impl Iterator<Item = QuotedPlaceholder<'_>> {
    let mut cursor = 0;
    std::iter::from_fn(move || {
        let span = next_jinja_variable_expression(source, cursor)?;
        cursor = span.close + 2;
        Some(span)
    })
    .filter_map(move |span| quoted_placeholder(source, span))
}

fn is_scalar_expression(expression: &str) -> bool {
    let expression = expression.trim();
    if expression.is_empty()
        || expression.starts_with('"')
        || expression.starts_with('\'')
        || expression.contains("{%")
        || expression.contains("{{")
    {
        return false;
    }
    let base = expression
        .split('|')
        .next()
        .and_then(|part| part.split_whitespace().next())
        .unwrap_or_default();
    base.split('.')
        .all(|part| !part.is_empty() && is_identifier(part))
}

pub(crate) fn is_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
        && chars.all(is_identifier_char)
}

pub(crate) fn is_identifier_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

pub(crate) fn line_column(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(1, |line| line.chars().count() + 1);
    (line, column)
}

pub(crate) fn line_start(source: &str, line: usize) -> usize {
    source
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum()
}

#[cfg(test)]
mod location_tests {
    #[test]
    fn line_starts_round_trip_for_lf_crlf_and_unicode() {
        for source in [
            "first\nsecond\nthird",
            "first\r\nsecond\r\nthird",
            "é🙂\nλ\n終",
        ] {
            for line in 1..=3 {
                let offset = super::line_start(source, line);
                assert_eq!(super::line_column(source, offset), (line, 1));
            }
        }
    }

    #[test]
    fn single_pass_tag_search_matches_earliest_delimiter_at_character_boundaries() {
        for source in [
            "",
            "é{é{{#{#x#}{% raw %}",
            "{{{%{#",
            "{x{{a}}{% b %}{# c #}",
            "λ{",
            "ordinary text",
        ] {
            for cursor in (0..=source.len()).filter(|&at| source.is_char_boundary(at)) {
                let rest = &source[cursor..];
                let expected = [("{#", b'#'), ("{{", b'{'), ("{%", b'%')]
                    .into_iter()
                    .filter_map(|(delimiter, tag)| {
                        rest.find(delimiter).map(|at| (cursor + at, tag))
                    })
                    .min_by_key(|(at, _)| *at);
                assert_eq!(
                    super::next_tag(source, cursor),
                    expected,
                    "source={source:?} cursor={cursor}"
                );
            }
        }
    }

    #[test]
    fn non_ascii_whitespace_does_not_close_raw_block() {
        let source = "{% raw %}A{% endraw\u{a0}%}{{ x }}{% endraw %}|{{ x }}";
        let raw_start = "{% raw %}".len();
        let expected_end = source.find("{% endraw %}").unwrap() + "{% endraw %}".len();
        assert_eq!(super::raw_block_end(source, raw_start), Some(expected_end));
        let span = super::next_jinja_variable_expression(source, 0).unwrap();
        assert_eq!(span.open, source.rfind("{{ x }}").unwrap());
    }

    #[test]
    fn repeated_control_markers_do_not_close_raw_block() {
        let source = "{% raw %}A{%-- endraw %}{{ x }}{% endraw %}|{{ x }}";
        let expected_end = source.find("{% endraw %}").unwrap() + "{% endraw %}".len();
        assert_eq!(
            super::raw_block_end(source, "{% raw %}".len()),
            Some(expected_end)
        );
        let span = super::next_jinja_variable_expression(source, 0).unwrap();
        assert_eq!(span.open, source.rfind("{{ x }}").unwrap());
    }

    #[test]
    fn whitespace_after_control_marker_does_not_close_raw_block() {
        let source = "{% raw %}A{% endraw - %}{{ x }}{% endraw %}|{{ x }}";
        let expected_end = source.find("{% endraw %}").unwrap() + "{% endraw %}".len();
        assert_eq!(
            super::raw_block_end(source, "{% raw %}".len()),
            Some(expected_end)
        );
        let span = super::next_jinja_variable_expression(source, 0).unwrap();
        assert_eq!(span.open, source.rfind("{{ x }}").unwrap());
    }

    #[test]
    fn malformed_raw_openers_match_renderer_scanner_and_lint() {
        for opener in ["{%-- raw %}", "{% raw\u{a0}%}"] {
            let source = format!("{opener}{{{{ x | frontmatter_safe | yaml_safe }}}}");
            assert!(
                crate::render_template(&source, serde_json::json!({"x": "VISIBLE"})).is_err(),
                "{source:?}"
            );
            let span = super::next_jinja_variable_expression(&source, 0).unwrap();
            assert_eq!(
                &source[span.expression_start..span.close],
                " x | frontmatter_safe | yaml_safe "
            );
            let root = crate::fs_fixture::temp_root("malformed_raw_opener");
            crate::fs_fixture::write_file(&root.join("input.md.j2"), &source);
            let request = crate::ComposeRequest::file(
                "input.md.j2".into(),
                crate::ConfiningRoot::new(&root).unwrap(),
                crate::ComposePolicy::default(),
            );
            let diagnostics = crate::lint_request(&request).unwrap();
            assert!(
                diagnostics
                    .iter()
                    .any(|item| item.code == crate::codes::WARN_LINT_REDUNDANT_FILTER_CHAIN),
                "{source:?}: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn overlapping_raw_delimiter_matches_renderer_and_discovery() {
        for (template, expected) in [
            (
                "{% raw %}{% literal {% endraw %}{{ visible }}",
                "{% literal rendered",
            ),
            (
                "{% raw %}{% endraw_extra %}{{ hidden }}{% endraw %}{{ visible }}",
                "{% endraw_extra %}{{ hidden }}rendered",
            ),
        ] {
            let rendered =
                crate::render_template(template, serde_json::json!({"visible": "rendered"}))
                    .unwrap();
            assert_eq!(rendered, expected);
            let names = crate::discovery::discover_tokens_for(
                template,
                2,
                crate::discovery::ScanMode::ArgumentsOnly,
            );
            assert_eq!(names, [crate::VariableName::new("visible").unwrap()].into());
            let span = super::next_jinja_variable_expression(template, 0)
                .expect("rendered variable remains visible to lexical scanning");
            assert_eq!(
                template[span.expression_start..span.close].trim(),
                "visible"
            );
        }
    }

    #[test]
    fn columns_count_unicode_scalars_and_reset_after_crlf() {
        let source = "é🙂\r\nλ{{ value }}";
        assert_eq!(super::line_column(source, "é🙂".len()), (1, 3));
        assert_eq!(
            super::line_column(source, source.find("{{").unwrap()),
            (2, 2)
        );
        assert_eq!(super::line_column(source, 0), (1, 1));
    }
}

#[cfg(test)]
mod lexer_contract_tests {
    type SpanCase<'a> = (&'a str, &'a [&'a str], &'a [Option<&'a str>], &'a [&'a str]);

    fn expressions(source: &str) -> Vec<String> {
        let mut cursor = 0;
        let mut result = Vec::new();
        while let Some(span) = super::next_jinja_variable_expression(source, cursor) {
            result.push(source[span.expression_start..span.close].trim().to_owned());
            cursor = span.close + 2;
        }
        result
    }

    fn foldable(source: &str) -> Vec<Option<String>> {
        let mut cursor = 0;
        let mut result = Vec::new();
        while let Some(span) = super::next_foldable_expression(source, cursor) {
            result.push(
                span.close
                    .map(|close| source[span.open + 2..close].trim().to_owned()),
            );
            let Some(close) = span.close else { break };
            cursor = close + 2;
        }
        result
    }

    fn statements(source: &str) -> Vec<String> {
        let mut cursor = 0;
        let mut result = Vec::new();
        while let Some((_, end, text)) = super::next_statement(source, cursor) {
            result.push(text.trim().to_owned());
            cursor = end;
        }
        result
    }

    #[test]
    fn three_span_scanners_pin_existing_lexical_differences() {
        let cases: &[SpanCase<'_>] = &[
            (
                "{# {{ hidden }} {% set ignored = 0 %} #}{{ visible }}{% set tail = 1 %}",
                &["visible"],
                &[Some("visible")],
                &["set tail = 1"],
            ),
            (
                "{% raw %}{{ hidden }}{% set ignored = 0 %}{% endraw %}{{ visible }}{% set tail = 1 %}",
                &["visible"],
                &[Some("visible")],
                &["set tail = 1"],
            ),
            ("{{ broken {% set tail = 1 %}", &[], &[None], &[]),
            ("{# unfinished {{ visible }}", &[], &[], &[]),
            ("{% unfinished {{ visible }}", &[], &[], &[]),
            (
                "[[ custom ]] {{ visible }} {% set tail = 1 %}",
                &["visible"],
                &[Some("visible")],
                &["set tail = 1"],
            ),
            (
                "{{- value -}}{%+ set tail = 1 +%}",
                &["- value -"],
                &[Some("- value -")],
                &["+ set tail = 1 +"],
            ),
            (
                r#"{{ "}}" ~ value }}{% set marker = "%}" %}{% set tail = 1 %}"#,
                &["\""],
                &[Some(r#""}}" ~ value"#)],
                &[r#"set marker = "%}""#, "set tail = 1"],
            ),
            (
                "{{{ hidden }}} {{ visible }}",
                &["{ hidden", "visible"],
                &[Some("visible")],
                &[],
            ),
        ];
        for (source, expected_expressions, expected_foldable, expected_statements) in cases {
            assert_eq!(
                expressions(source),
                *expected_expressions,
                "source={source:?}"
            );
            assert_eq!(
                foldable(source),
                expected_foldable
                    .iter()
                    .map(|text| text.map(str::to_owned))
                    .collect::<Vec<_>>(),
                "source={source:?}"
            );
            assert_eq!(
                statements(source),
                *expected_statements,
                "source={source:?}"
            );
        }
    }
}
