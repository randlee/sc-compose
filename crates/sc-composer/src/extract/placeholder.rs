//! Attributes a template parse error to a placeholder only when the parser stopped inside one.

use std::ops::Range;

use crate::template_scanner::next_jinja_variable_expression;

fn placeholder_spans(source: &str) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut cursor = 0;
    while let Some(span) = next_jinja_variable_expression(source, cursor) {
        cursor = span.close + 2;
        spans.push(span.open..cursor);
    }
    spans
}

fn inside_placeholder(source: &str, offset: usize) -> bool {
    placeholder_spans(source)
        .iter()
        .any(|span| span.contains(&offset))
}

/// `serde_json` reports a 1-based line and a 1-based byte column.
pub(super) fn json_error_in_placeholder(source: &str, error: &serde_json::Error) -> bool {
    if error.line() == 0 {
        return false;
    }
    let line_start: usize = source
        .split_inclusive('\n')
        .take(error.line() - 1)
        .map(str::len)
        .sum();
    inside_placeholder(source, line_start + error.column().saturating_sub(1))
}

pub(super) fn toml_error_in_placeholder(source: &str, error: &toml::de::Error) -> bool {
    error
        .span()
        .is_some_and(|span| inside_placeholder(source, span.start))
}

#[cfg(test)]
mod tests {
    use super::placeholder_spans;

    #[test]
    fn placeholder_spans_skip_comments() {
        assert_eq!(
            placeholder_spans("a {{ x }} b {# {{ y }} #} {{ z }}"),
            vec![2..9, 26..33]
        );
    }
}
