//! Statement-aware template variable discovery.

use std::collections::{BTreeMap, BTreeSet};

use crate::frontmatter::ParsedTemplate;
use crate::types::VariableName;

mod identifiers;
mod scanner;
mod scope;

use identifiers::collect_identifiers;
use scanner::{Delimiter, ExpressionDelimiters, walk_template};
use scope::{
    LoopScope, parse_bare_for_loop_over, parse_for_loop_scope, parse_macro_scope, parse_set_scope,
    parse_with_scope,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScopeKind {
    Root,
    For,
    With,
    Macro,
    Call,
    Block,
}

/// Discovery syntax is independent of whether undeclared references are fatal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScanMode {
    /// Preserve the v1.7.0 whole-statement and literal-region scan.
    WholeStatement,
    /// Skip tag names, filter targets, comments and literal raw-block bodies.
    ArgumentsOnly,
}

/// Discover declared template variable tokens without running full validation.
///
/// Returns the set of variable names referenced by `text` using the standard
/// double-brace `{{ name }}` expression delimiters.
#[must_use]
pub fn discover_tokens(text: &str) -> BTreeSet<VariableName> {
    discover_tokens_with_brace_count(text, 2)
}

/// Discover declared template variable tokens for a caller-provided brace count.
#[must_use]
pub fn discover_tokens_with_brace_count(text: &str, brace_count: usize) -> BTreeSet<VariableName> {
    discover_tokens_for(text, brace_count, ScanMode::WholeStatement)
}

/// Brace-count discovery with an explicit compatibility or argument-only scan.
pub(crate) fn discover_tokens_for(
    text: &str,
    brace_count: usize,
    mode: ScanMode,
) -> BTreeSet<VariableName> {
    if brace_count < 2 {
        return BTreeSet::new();
    }

    discover_delimited_tokens(
        text,
        &"{".repeat(brace_count),
        &"}".repeat(brace_count),
        mode,
    )
}

/// Discover template variable tokens using caller-provided expression
/// delimiters.
#[must_use]
pub fn discover_tokens_with_delimiters(
    text: &str,
    open_delimiter: &str,
    close_delimiter: &str,
) -> BTreeSet<VariableName> {
    discover_delimited_tokens(
        text,
        open_delimiter,
        close_delimiter,
        ScanMode::WholeStatement,
    )
}

/// Delimiter discovery with an explicit compatibility or argument-only scan.
pub(crate) fn discover_delimited_tokens(
    text: &str,
    open_delimiter: &str,
    close_delimiter: &str,
    mode: ScanMode,
) -> BTreeSet<VariableName> {
    if open_delimiter.is_empty() || close_delimiter.is_empty() {
        return BTreeSet::new();
    }

    let mut tokens = BTreeSet::new();
    let mut scopes = vec![LoopScope::default()];
    let mut scope_kinds = vec![ScopeKind::Root];
    let expression_delimiters =
        ExpressionDelimiters::with_delimiters(open_delimiter, close_delimiter);
    walk_template(
        text,
        &expression_delimiters,
        mode == ScanMode::ArgumentsOnly,
        |delimiter, expression| {
            match delimiter {
                Delimiter::Expression => collect_identifiers(expression, &scopes, &mut tokens),
                Delimiter::Statement => {
                    discover_statement(
                        expression,
                        mode,
                        &mut scopes,
                        &mut scope_kinds,
                        &mut tokens,
                    );
                }
            }
            false
        },
    );
    tokens
}

fn discover_statement(
    expression: &str,
    mode: ScanMode,
    scopes: &mut Vec<LoopScope>,
    scope_kinds: &mut Vec<ScopeKind>,
    tokens: &mut BTreeSet<VariableName>,
) {
    if let Some(loop_scope) = parse_for_loop_scope(expression, scopes, tokens) {
        scopes.push(loop_scope.scope);
        scope_kinds.push(ScopeKind::For);
    } else if expression.starts_with("endfor") {
        pop_scope(scopes, scope_kinds, ScopeKind::For);
    } else if let Some(names) = parse_set_scope(expression, scopes, tokens) {
        if let Some(scope) = scopes.last_mut() {
            scope.bound_names.extend(names);
        }
    } else if let Some(scope) = parse_with_scope(expression, scopes, tokens) {
        scopes.push(scope);
        scope_kinds.push(ScopeKind::With);
    } else if expression.starts_with("endwith") {
        pop_scope(scopes, scope_kinds, ScopeKind::With);
    } else if let Some((name, scope)) = parse_macro_scope(expression, scopes, tokens) {
        if let Some(current_scope) = scopes.last_mut() {
            current_scope.bound_names.insert(name);
        }
        scopes.push(scope);
        scope_kinds.push(ScopeKind::Macro);
    } else if expression.starts_with("endmacro") {
        pop_scope(scopes, scope_kinds, ScopeKind::Macro);
    } else if matches!(statement_name(expression), Some("call")) {
        let arguments = statement_arguments(expression);
        collect_identifiers(&mask_leading_identifier(arguments), scopes, tokens);
        scopes.push(LoopScope {
            bound_names: ["caller".to_owned()].into(),
        });
        scope_kinds.push(ScopeKind::Call);
    } else if expression.starts_with("endcall") {
        pop_scope(scopes, scope_kinds, ScopeKind::Call);
    } else if matches!(statement_name(expression), Some("block")) {
        scopes.push(LoopScope::default());
        scope_kinds.push(ScopeKind::Block);
    } else if expression.starts_with("endblock") {
        pop_scope(scopes, scope_kinds, ScopeKind::Block);
    } else if mode == ScanMode::WholeStatement {
        // v1.7.0 default scan: the whole statement is scanned, tag name included.
        collect_identifiers(expression, scopes, tokens);
    } else {
        let arguments = statement_arguments(expression);
        if matches!(statement_name(expression), Some("filter" | "call")) {
            collect_identifiers(&mask_leading_identifier(arguments), scopes, tokens);
        } else {
            collect_identifiers(arguments, scopes, tokens);
        }
    }
}

fn pop_scope(scopes: &mut Vec<LoopScope>, scope_kinds: &mut Vec<ScopeKind>, expected: ScopeKind) {
    if scope_kinds.last() == Some(&expected) {
        scopes.pop();
        scope_kinds.pop();
    }
}

/// Drop the leading tag name of a statement (`if`, `autoescape`,
/// `endautoescape`, ...): it names the block, never a variable.
fn statement_arguments(statement: &str) -> &str {
    let tag_end = statement_name(statement).map_or(statement.len(), str::len);
    &statement[tag_end..]
}

fn statement_name(statement: &str) -> Option<&str> {
    statement
        .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .next()
        .filter(|name| !name.is_empty())
}

/// Blank a statement's first bare identifier while retaining its expression
/// arguments. Filter and call targets are Jinja syntax; their arguments can
/// still reference template variables.
fn mask_leading_identifier(arguments: &str) -> String {
    let mut masked = arguments.chars().collect::<Vec<_>>();
    let start = masked
        .iter()
        .position(|character| !character.is_ascii_whitespace())
        .unwrap_or(masked.len());
    let end = masked[start..]
        .iter()
        .position(|character| !character.is_ascii_alphanumeric() && *character != '_')
        .map_or(masked.len(), |offset| start + offset);
    for character in &mut masked[start..end] {
        *character = ' ';
    }
    masked.into_iter().collect()
}

/// Return whether `text` contains a bare-identifier loop over `variable`.
pub(crate) fn has_bare_for_loop_over(text: &str, variable: &str) -> bool {
    let expression_delimiters = ExpressionDelimiters::with_delimiters("{{", "}}");
    let mut found = false;
    walk_template(
        text,
        &expression_delimiters,
        false,
        |delimiter, expression| {
            if matches!(delimiter, Delimiter::Statement)
                && parse_bare_for_loop_over(expression, variable)
            {
                found = true;
                return true;
            }
            false
        },
    );
    found
}

/// Discover tokens for every parsed pass using that pass's brace count.
#[must_use]
pub fn discover_all_pass_tokens(
    parsed: &ParsedTemplate,
) -> BTreeMap<usize, BTreeSet<VariableName>> {
    discover_all_pass_tokens_for(parsed, ScanMode::WholeStatement)
}

/// Per-pass discovery with an explicit compatibility or argument-only scan.
pub(crate) fn discover_all_pass_tokens_for(
    parsed: &ParsedTemplate,
    mode: ScanMode,
) -> BTreeMap<usize, BTreeSet<VariableName>> {
    parsed
        .passes()
        .iter()
        .map(|frontmatter| {
            let pass_number = usize::from(frontmatter.pass_number());
            let brace_count = pass_number + 1;
            (
                pass_number,
                discover_tokens_for(parsed.body(), brace_count, mode),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        discover_all_pass_tokens, discover_tokens, discover_tokens_with_brace_count,
        discover_tokens_with_delimiters, has_bare_for_loop_over,
    };
    use crate::parse_template_document;

    fn discover_tokens_for(
        text: &str,
        brace_count: usize,
        arguments_only: bool,
    ) -> std::collections::BTreeSet<crate::VariableName> {
        let mode = if arguments_only {
            super::ScanMode::ArgumentsOnly
        } else {
            super::ScanMode::WholeStatement
        };
        super::discover_tokens_for(text, brace_count, mode)
    }

    #[test]
    fn leading_statement_whitespace_control_marker_is_not_a_token() {
        let tokens = discover_tokens("{%- if true %}Hi{% endif %}");

        assert!(tokens.is_empty(), "unexpected tokens: {tokens:?}");
    }

    #[test]
    fn trailing_statement_whitespace_control_marker_is_not_a_token() {
        let tokens = discover_tokens("{% if true -%}Hi{% endif %}");

        assert!(tokens.is_empty(), "unexpected tokens: {tokens:?}");
    }

    #[test]
    fn trailing_plus_marker_is_shared_by_token_and_loop_discovery() {
        let template = "{% for item in items +%}{{ item }}{% endfor %}";

        assert_eq!(
            discover_tokens(template),
            [crate::VariableName::new("items").unwrap()].into()
        );
        assert!(has_bare_for_loop_over(template, "items"));
    }

    #[test]
    fn bare_for_loop_detection_matches_the_contract_matrix() {
        let cases = [
            (
                "simple bare loop",
                "{% for item in items %}{{ item }}{% endfor %}",
                "items",
                true,
            ),
            (
                "nested bare loop",
                "{% for group in groups %}{% for item in items %}{{ item }}{% endfor %}{% endfor %}",
                "items",
                true,
            ),
            (
                "filtered loop",
                "{% for item in items|sort %}{{ item }}{% endfor %}",
                "items",
                false,
            ),
            (
                "no loop",
                "{% if items %}{{ items }}{% endif %}",
                "items",
                false,
            ),
        ];

        for (description, template, variable, expected) in cases {
            assert_eq!(
                has_bare_for_loop_over(template, variable),
                expected,
                "unexpected result for {description}"
            );
        }
    }

    #[test]
    fn both_statement_whitespace_control_markers_are_not_tokens() {
        let tokens = discover_tokens("{%- if true -%}Hi{%- endif -%}");

        assert!(tokens.is_empty(), "unexpected tokens: {tokens:?}");
    }

    #[test]
    fn plus_whitespace_control_markers_match_minus_and_plain_tags() {
        let tokens = discover_tokens_for(
            "{%+ if u +%}a{% endif %}{%+ for i in xs +%}{{ i }}{% endfor %}{%+ set y = 1 +%}{{ y }}{%+ raw +%}{{ hidden }}{% endraw %}",
            2,
            true,
        );

        assert_eq!(
            tokens,
            [
                crate::VariableName::new("u").unwrap(),
                crate::VariableName::new("xs").unwrap(),
            ]
            .into()
        );
    }

    #[test]
    fn expression_whitespace_control_markers_are_stripped() {
        let tokens = discover_tokens("{{- name -}}");

        assert_eq!(tokens, [crate::VariableName::new("name").unwrap()].into());
    }

    #[test]
    fn kebab_case_variable_names_remain_intact() {
        let tokens = discover_tokens("{{ task-id }}");

        assert_eq!(
            tokens,
            [crate::VariableName::new("task-id").unwrap()].into()
        );
    }

    #[test]
    fn numeric_subscripts_and_slices_do_not_become_tokens() {
        let tokens = discover_tokens("{{ items[0] }} {{ items[1:2] }}");

        assert_eq!(tokens, [crate::VariableName::new("items").unwrap()].into());
    }

    #[test]
    fn numeric_subscripts_preserve_following_attribute_paths() {
        for (template, expected) in [
            ("{{ o[0].k }}", "o.k"),
            ("{{ report.rows[1].name }}", "report.rows.name"),
            ("{{ items[0] }}", "items"),
            ("{{ o.k }}", "o.k"),
        ] {
            assert_eq!(
                discover_tokens(template),
                [crate::VariableName::new(expected).unwrap()].into(),
                "{template}"
            );
        }
    }

    #[test]
    fn indexed_attributes_keep_loop_scope_and_malformed_prefix_behavior() {
        assert_eq!(
            discover_tokens("{% for item in items %}{{ item[0].k }}{% endfor %}"),
            [crate::VariableName::new("items").unwrap()].into()
        );
        assert_eq!(
            discover_tokens("{{ 1[0].k }}"),
            [crate::VariableName::new(".k").unwrap()].into()
        );
    }

    #[test]
    fn loop_builtins_are_not_discovered_inside_a_loop() {
        let tokens = discover_tokens("{% for it in items %}{{ it }}{{ loop.index0 }}{% endfor %}");

        assert_eq!(tokens, [crate::VariableName::new("items").unwrap()].into());
    }

    #[test]
    fn binary_operator_fragments_are_not_tokens() {
        let tokens = discover_tokens("{{ a - b }}");

        assert_eq!(
            tokens,
            [
                crate::VariableName::new("a").unwrap(),
                crate::VariableName::new("b").unwrap(),
            ]
            .into()
        );
    }

    #[test]
    fn filter_names_are_not_discovered_as_variables() {
        let tokens = discover_tokens("{{ x | e }} {{ x | e | lower }}");

        assert_eq!(tokens, [crate::VariableName::new("x").unwrap()].into());
    }

    #[test]
    fn set_locals_and_filter_names_are_not_discovered_as_variables() {
        let tokens = discover_tokens("{% set greeting = 'Hi ' + name %}{{ greeting | e | lower }}");

        assert_eq!(tokens, [crate::VariableName::new("name").unwrap()].into());
    }

    #[test]
    fn loop_builtins_outside_a_loop_remain_undeclared() {
        let tokens = discover_tokens("{{ loop.last }}");

        assert!(tokens.contains(&crate::VariableName::new("loop.last").unwrap()));
    }

    #[test]
    fn block_tag_names_are_not_discovered_as_variables() {
        let tokens = discover_tokens_for(
            "{% autoescape false -%}{{ body }}{%- endautoescape %}{% with %}{% endwith %}",
            2,
            true,
        );

        assert_eq!(tokens, [crate::VariableName::new("body").unwrap()].into());
    }

    #[test]
    fn test_names_and_is_keyword_are_not_discovered_as_variables() {
        let tokens = discover_tokens(
            "{% if x is defined and x | trim %}{{ x }}{% endif %}{% if y is not none %}{{ y is divisibleby(z) }}{% endif %}",
        );

        assert_eq!(
            tokens,
            [
                crate::VariableName::new("x").unwrap(),
                crate::VariableName::new("y").unwrap(),
                crate::VariableName::new("z").unwrap(),
            ]
            .into()
        );
    }

    #[test]
    fn strict_discovery_skips_comments_and_raw_blocks() {
        let tokens = discover_tokens_for(
            "{# bd uses `{{name}}` and {% if other %} here #}{% raw %}{{ literal }}{% endraw %}{{ x }}",
            2,
            true,
        );

        assert_eq!(tokens, [crate::VariableName::new("x").unwrap()].into());
        assert_eq!(
            discover_tokens_for("{# {{{ hidden }}} #}{{{ outer }}}", 3, true),
            [crate::VariableName::new("outer").unwrap()].into()
        );
    }

    #[test]
    fn default_discovery_keeps_v170_tokens_inside_comments_and_raw_blocks() {
        let names = |text: &str| {
            discover_tokens(text)
                .iter()
                .map(|name| name.as_str().to_owned())
                .collect::<Vec<_>>()
        };

        assert_eq!(names("x{# {{ b }} #}y\n"), ["b"]);
        assert_eq!(
            names("{% raw %}{{ a }}{% endraw %}\n"),
            ["a", "endraw", "raw"]
        );
    }

    #[test]
    fn filter_argument_references_remain_discovered() {
        let tokens = discover_tokens("{{ x | default(other_var) }}");

        assert!(tokens.contains(&crate::VariableName::new("x").unwrap()));
        assert!(tokens.contains(&crate::VariableName::new("other_var").unwrap()));
    }

    #[test]
    fn custom_delimiters_are_scanned_without_matching_standard_expressions() {
        let tokens =
            discover_tokens_with_delimiters("{{ standard }} [[ custom.value ]]", "[[", "]]");

        assert_eq!(
            tokens,
            [crate::VariableName::new("custom.value").unwrap()].into()
        );
    }

    #[test]
    fn brace_count_and_unclosed_delimiters_keep_scanner_boundaries() {
        assert_eq!(
            discover_tokens_with_brace_count("{{{ outer }}} {{ inner }}", 3),
            [crate::VariableName::new("outer").unwrap()].into()
        );
        assert!(discover_tokens("{{ unclosed").is_empty());
        assert!(discover_tokens("{% for item in items").is_empty());
    }

    #[test]
    fn nested_shadowed_scopes_keep_outer_and_iterable_references() {
        let tokens = discover_tokens(
            "{% for item in items %}{% for item in nested %}{{ item.name }} {{ report.url }}{% endfor %}{% endfor %}",
        );

        assert_eq!(
            tokens,
            [
                crate::VariableName::new("items").unwrap(),
                crate::VariableName::new("nested").unwrap(),
                crate::VariableName::new("report.url").unwrap(),
            ]
            .into()
        );
    }

    #[test]
    fn quoted_literals_and_filter_names_are_masked_but_arguments_remain() {
        let tokens =
            discover_tokens("{{ \"literal.variable\" }} {{ value | default(fallback) | lower }}");

        assert_eq!(
            tokens,
            [
                crate::VariableName::new("fallback").unwrap(),
                crate::VariableName::new("value").unwrap(),
            ]
            .into()
        );
    }

    #[test]
    fn locals_cover_block_tuple_with_macro_call_and_recursive_for_forms() {
        let tokens = discover_tokens_for(
            "{% set y %}hi{% endset %}{{ y }}{% set a, c = 1, 2 %}{{ a }}{{ c }}{% with q = 1 %}{{ q }}{% endwith %}{% macro m(p) %}{{ p }}{{ caller() }}{% endmacro %}{{ m(1) }}{% call m() %}body{% endcall %}{% for i in xs if i recursive %}{{ i }}{{ loop() }}{% endfor %}",
            2,
            true,
        );

        assert_eq!(tokens, [crate::VariableName::new("xs").unwrap()].into());
    }

    #[test]
    fn macro_default_parameters_bind_names_and_keep_defaults_referenced() {
        let tokens =
            discover_tokens("{% macro m(a, b=fallback) %}{{ a }}{{ b }}{% endmacro %}{{ m(1) }}");

        assert_eq!(
            tokens,
            [crate::VariableName::new("fallback").unwrap()].into()
        );
    }

    #[test]
    fn unmatched_closing_tag_does_not_pop_another_scope_kind() {
        let tokens = discover_tokens("{% for x in xs %}{% endwith %}{{ x }}{% endfor %}");

        assert_eq!(tokens, [crate::VariableName::new("xs").unwrap()].into());
    }

    #[test]
    fn block_locals_do_not_leak_past_endblock() {
        let tokens = discover_tokens("{% block b %}{% set y = 1 %}{{ y }}{% endblock %}{{ y }}");

        assert_eq!(tokens, [crate::VariableName::new("y").unwrap()].into());
    }

    #[test]
    fn quoted_closing_delimiters_do_not_hide_later_identifiers() {
        for (template, brace_count) in [
            (r#"{{ "}}" ~ u }}"#, 2),
            (r#"{{{ "}}}" ~ u }}}"#, 3),
            (r#"{% set x = "}}" ~ u %}{{ x }}"#, 2),
        ] {
            assert_eq!(
                discover_tokens_with_brace_count(template, brace_count),
                [crate::VariableName::new("u").unwrap()].into(),
                "template: {template}"
            );
        }
    }

    #[test]
    fn double_braces_can_open_a_dict_literal_without_loosening_higher_braces() {
        assert_eq!(
            discover_tokens_with_brace_count(r#"{{{"a": u}["a"] }}"#, 2),
            [crate::VariableName::new("u").unwrap()].into()
        );
        assert!(discover_tokens_with_brace_count(r#"{{{ "x" ~ y }}}"#, 2).is_empty());
        assert!(discover_tokens_with_brace_count("{{{{ outer }}}}", 3).is_empty());
    }

    #[test]
    fn pass_maps_use_each_pass_brace_count() {
        let parsed = parse_template_document(
            "---\npass: 1\n---\n---\npass: 2\n---\n{{ inner }} {{{ outer }}}",
        )
        .unwrap();

        let tokens = discover_all_pass_tokens(&parsed);

        assert_eq!(
            tokens.get(&1).cloned().unwrap_or_default(),
            [crate::VariableName::new("inner").unwrap()].into()
        );
        assert_eq!(
            tokens.get(&2).cloned().unwrap_or_default(),
            [crate::VariableName::new("outer").unwrap()].into()
        );
    }

    fn names(tokens: &std::collections::BTreeSet<crate::VariableName>) -> Vec<String> {
        tokens
            .iter()
            .map(|token| token.as_str().to_owned())
            .collect()
    }

    #[test]
    fn closing_delimiter_advancement_keeps_later_expressions_discoverable() {
        // A `}}}` run is not a closing delimiter for a `{{` expression, so
        // scanning must advance past it and still reach the next expression.
        for strict in [false, true] {
            let found = names(&discover_tokens_for("x{{ a }}} y {{ b }}", 2, strict));

            assert!(
                found.contains(&"a".to_owned()),
                "strict={strict}: {found:?}"
            );
            assert!(
                found.contains(&"b".to_owned()),
                "strict={strict}: {found:?}"
            );
        }
    }

    #[test]
    fn closing_delimiter_inside_string_literal_does_not_end_the_expression() {
        for strict in [false, true] {
            let found = names(&discover_tokens_for(r#"{{ "}}" ~ a }}{{ b }}"#, 2, strict));

            assert_eq!(found, ["a", "b"], "strict={strict}");
        }
    }

    #[test]
    fn unterminated_expression_yields_no_tokens_and_does_not_hang() {
        for strict in [false, true] {
            assert!(
                discover_tokens_for("{{ a ", 2, strict).is_empty(),
                "strict={strict}"
            );
        }
    }

    #[test]
    fn strict_flag_changes_only_comment_and_raw_handling() {
        let text = "{# {{ c }} #}{% raw %}{{ r }}{% endraw %}{{ v }}";

        assert_eq!(names(&discover_tokens_for(text, 2, true)), ["v"]);
        let default = names(&discover_tokens_for(text, 2, false));
        for expected in ["c", "r", "v"] {
            assert!(default.contains(&expected.to_owned()), "{default:?}");
        }
    }

    #[test]
    fn strict_discovery_uses_renderer_raw_tag_markers() {
        for text in [
            "{% raw %}{%-- endraw %}{{ visible }}{% endraw %}",
            "{% raw %}{% endraw\u{a0}%}{{ visible }}{% endraw %}",
        ] {
            assert_eq!(names(&discover_tokens_for(text, 2, true)), ["visible"]);
        }
    }
}
