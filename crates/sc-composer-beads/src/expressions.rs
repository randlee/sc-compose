//! Lexical folding of ordinary `{{ expr }}` expressions into the formula's
//! `{{{ expr }}}` composition delimiters.
//!
//! A formula renders in exactly one pass. When sc-compose owns ordinary Beads
//! expressions, each source `{{ expr }}` is rewritten to `{{{ expr }}}` before
//! that pass, so both forms share one context, one strict token scan and one
//! render. Rendered values are never parsed again, so no value can form or
//! hide template syntax.
//!
//! The scanner follows the renderer's lexer. A tag starts at the leftmost of
//! `{{{`, `{%` or `{#`; an ordinary `{{` is folded only when no such tag
//! starts inside it, so `{{%` and `{{#` are a literal `{` before a statement
//! or comment. Comments, statements, composition expressions and
//! `{% raw %}` blocks are copied unchanged. Expression and statement ends are
//! found outside string literals and open brackets.

/// Rewrite every source `{{ expr }}` outside comments, statements, raw blocks
/// and `{{{ ... }}}` expressions to `{{{ expr }}}`.
pub(crate) fn fold_bead_expressions(text: &str) -> String {
    let mut output = String::with_capacity(text.len() + text.len() / 16);
    let mut position = 0;
    while let Some(span) = sc_composer::template_scanner::next_foldable_expression(text, position) {
        output.push_str(&text[position..span.open]);
        output.push_str("{{{");
        let Some(close) = span.close else {
            output.push_str(&text[span.open + 2..]);
            return output;
        };
        output.push_str(&text[span.open + 2..close]);
        output.push_str("}}}");
        position = close + 2;
    }
    output.push_str(&text[position..]);
    output
}

#[cfg(test)]
mod tests {
    use super::fold_bead_expressions;

    #[test]
    fn shared_scanner_byte_exact_oracle() {
        let cases = [
            (
                "{% raw %} }} {{ stray {% nope %} {% endraw %}{{x}}",
                "{% raw %} }} {{ stray {% nope %} {% endraw %}{{{x}}}",
            ),
            ("{{ \"a}}b\" ~ value }}", "{{{ \"a}}b\" ~ value }}}"),
            ("{{ fn([{'a': [1, 2]}]) }}", "{{{ fn([{'a': [1, 2]}]) }}}"),
            (
                "{# {{ hidden }} {% raw %} #}{{shown}}",
                "{# {{ hidden }} {% raw %} #}{{{shown}}}",
            ),
            (
                "{% raw %}{{ x }} {% endraw %} {{ y }}",
                "{% raw %}{{ x }} {% endraw %} {{{ y }}}",
            ),
            ("{{ unclosed", "{{{ unclosed"),
        ];
        for (source, expected) in cases {
            assert_eq!(fold_bead_expressions(source), expected, "{source:?}");
        }
    }

    #[test]
    fn folds_ordinary_expressions_only_outside_other_tags() {
        let cases = [
            ("a {{ x }} b", "a {{{ x }}} b"),
            ("{{x|upper}}{{- y -}}", "{{{x|upper}}}{{{- y -}}}"),
            ("{{{ x }}} {{ y }}", "{{{ x }}} {{{ y }}}"),
            ("{{{ '}}' }}}", "{{{ '}}' }}}"),
            ("{{ '}}' ~ x }}", "{{{ '}}' ~ x }}}"),
            ("{# {{ x }} #}{{ y }}", "{# {{ x }} #}{{{ y }}}"),
            (
                "{% if '{{' %}{{ x }}{% endif %}",
                "{% if '{{' %}{{{ x }}}{% endif %}",
            ),
            (
                "{% raw %}{{ x }}{% endraw %}{{ y }}",
                "{% raw %}{{ x }}{% endraw %}{{{ y }}}",
            ),
            (
                "{%- raw -%}{{ x }}{%- endraw +%}",
                "{%- raw -%}{{ x }}{%- endraw +%}",
            ),
            ("{{{{ x }}}}", "{{{{ x }}}}"),
            ("{ {x} }", "{ {x} }"),
            ("{{ unterminated", "{{{ unterminated"),
            ("{{% if 1 %}{% endif %}}", "{{% if 1 %}{% endif %}}"),
            ("{{# c #}{{ x }}}", "{{# c #}{{{ x }}}}"),
            (
                "{% raw %}{%-- endraw %}{{ x }}{% endraw %}",
                "{% raw %}{%-- endraw %}{{ x }}{% endraw %}",
            ),
            (
                "{% raw %}{% endraw\u{a0}%}{{ x }}{% endraw %}",
                "{% raw %}{% endraw\u{a0}%}{{ x }}{% endraw %}",
            ),
            ("{% rawx %}{{ x }}", "{% rawx %}{{{ x }}}"),
            ("ü{{ x }}é", "ü{{{ x }}}é"),
            ("{{ {\"a\": {\"b\": 1}} }}", "{{{ {\"a\": {\"b\": 1}} }}}"),
            ("{{ (x) }}{{ [x][0] }}", "{{{ (x) }}}{{{ [x][0] }}}"),
            (
                "{% if {'a': 1}%}x{% endif %}",
                "{% if {'a': 1}%}x{% endif %}",
            ),
        ];
        for (source, expected) in cases {
            assert_eq!(fold_bead_expressions(source), expected, "{source}");
        }
    }
}
