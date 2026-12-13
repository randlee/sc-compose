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
    while let Some(tag) = crate::jinja_lexer::next_rendering_tag(source, search_start) {
        if tag.kind == crate::jinja_lexer::TagKind::Variable {
            return Some(JinjaVariableExpressionSpan {
                open: tag.open,
                expression_start: tag.open + 2,
                close: tag.end - 2,
            });
        }
        search_start = tag.end;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::next_jinja_variable_expression;

    #[test]
    fn variable_scan_skips_exact_unspaced_and_marked_raw_blocks() {
        for raw in [
            "{%raw%}{{ a }}{% endraw %}",
            "{%- raw -%}{{ a }}{%- endraw -%}",
        ] {
            assert!(next_jinja_variable_expression(raw, 0).is_none());
            let source = format!("{raw} {{{{ shown }}}}");
            let span = next_jinja_variable_expression(&source, 0).unwrap();
            assert_eq!(&source[span.open..span.close + 2], "{{ shown }}");
            assert!(next_jinja_variable_expression(&source, span.close + 2).is_none());
        }
    }

    #[test]
    fn variable_scan_skips_marked_raw_blocks_and_quoted_closing_delimiters() {
        for source in [
            r#"{{ "}}" }} {{ shown }}"#,
            r#"{%- raw -%}{{ hidden }}{% endraw %}{{ "}}" }} {{ shown }}"#,
        ] {
            let first = next_jinja_variable_expression(source, 0).unwrap();
            assert_eq!(&source[first.open..first.close + 2], r#"{{ "}}" }}"#);
            let second = next_jinja_variable_expression(source, first.close + 2).unwrap();
            assert_eq!(&source[second.open..second.close + 2], "{{ shown }}");
            assert!(next_jinja_variable_expression(source, second.close + 2).is_none());
        }
    }
}

#[cfg(test)]
mod conservative_tests {
    #[test]
    fn escaped_quote_syntax_remains_visible_to_conservative_scans() {
        let source = r#"{"value": "{{ value.foo[\"key\"] }}"}"#;
        let span = super::next_jinja_variable_expression(source, 0).unwrap();
        assert_eq!(
            &source[span.open..span.close + 2],
            r#"{{ value.foo[\"key\"] }}"#
        );
    }
}
