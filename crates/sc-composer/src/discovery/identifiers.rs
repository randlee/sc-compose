use crate::template_scanner::is_identifier_char;
use std::collections::BTreeSet;

use crate::types::{VariableName, is_variable_name_char};

use super::scope::LoopScope;

const LOOP_CONTEXT_NAMES: &[&str] = &[
    "loop",
    "loop.index",
    "loop.index0",
    "loop.revindex",
    "loop.revindex0",
    "loop.first",
    "loop.last",
    "loop.length",
    "loop.depth",
    "loop.depth0",
    "loop.cycle",
];

const KEYWORDS: &[&str] = &[
    "if",
    "else",
    "elif",
    "endif",
    "for",
    "endfor",
    "in",
    "set",
    "true",
    "false",
    "none",
    "True",
    "False",
    "None",
    "not",
    "is",
    "and",
    "or",
    "block",
    "endblock",
    "macro",
    "endmacro",
    "filter",
    "endfilter",
    "with",
    "endwith",
    "call",
    "endcall",
    "recursive",
];

pub(super) fn collect_identifiers(
    expression: &str,
    scopes: &[LoopScope],
    tokens: &mut BTreeSet<VariableName>,
) {
    let bound_names = scopes
        .iter()
        .flat_map(|scope| scope.bound_names.iter().map(String::as_str))
        .collect::<BTreeSet<_>>();

    let masked_expression = mask_test_names(&mask_filter_names(&mask_quoted_literals(expression)));
    let masked_expression = join_indexed_attributes(&masked_expression);
    for candidate in masked_expression.split(|character: char| !is_variable_name_char(character)) {
        if candidate.is_empty()
            || KEYWORDS.contains(&candidate)
            || !candidate
                .chars()
                .any(|character| character.is_ascii_alphabetic())
            || is_builtin_function_call(candidate, &masked_expression)
        {
            continue;
        }
        let root = candidate.split('.').next().unwrap_or(candidate);
        if bound_names.contains(root) || is_loop_context_name(candidate, &masked_expression, scopes)
        {
            continue;
        }
        if let Ok(variable) = VariableName::new(candidate) {
            tokens.insert(variable);
        }
    }
}

fn is_builtin_function_call(candidate: &str, expression: &str) -> bool {
    candidate == "raise_exception"
        && expression.match_indices(candidate).all(|(start, _)| {
            let end = start + candidate.len();
            let before = expression[..start].chars().next_back();
            let after = &expression[end..];
            before.is_some_and(is_variable_name_char)
                || after.chars().next().is_some_and(is_variable_name_char)
                || after.trim_start().starts_with('(')
        })
}

fn join_indexed_attributes(expression: &str) -> String {
    let chars: Vec<char> = expression.chars().collect();
    let mut result = String::with_capacity(expression.len());
    let mut cursor = 0;
    while cursor < chars.len() {
        if chars[cursor] == '[' {
            let prefix_start = (0..cursor)
                .rev()
                .find(|&i| !is_variable_name_char(chars[i]))
                .map_or(0, |i| i + 1);
            let mut end = cursor + 1;
            while end < chars.len() && chars[end].is_ascii_digit() {
                end += 1;
            }
            if prefix_start < cursor
                && (chars[prefix_start].is_ascii_alphabetic() || chars[prefix_start] == '_')
                && is_identifier_char(chars[cursor - 1])
                && end > cursor + 1
                && chars.get(end) == Some(&']')
                && chars.get(end + 1) == Some(&'.')
                && chars
                    .get(end + 2)
                    .is_some_and(|c| c.is_ascii_alphabetic() || *c == '_')
            {
                cursor = end + 1;
                continue;
            }
        }
        result.push(chars[cursor]);
        cursor += 1;
    }
    result
}

fn is_loop_context_name(candidate: &str, expression: &str, scopes: &[LoopScope]) -> bool {
    if scopes.len() <= 1 {
        return false;
    }
    if candidate == "loop" {
        return true;
    }
    if candidate != "loop.cycle" {
        return LOOP_CONTEXT_NAMES.contains(&candidate);
    }

    let Some(start) = expression.find(candidate) else {
        return false;
    };
    expression[start + candidate.len()..]
        .trim_start()
        .starts_with('(')
}

fn mask_quoted_literals(expression: &str) -> String {
    let mut quote = crate::template_scanner::QuoteState::default();
    expression
        .chars()
        .map(|character| {
            if quote.consume(character) {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn mask_filter_names(expression: &str) -> String {
    let mut masked = expression.chars().collect::<Vec<_>>();
    let mut cursor = 0;
    while cursor < masked.len() {
        if masked[cursor] != '|' {
            cursor += 1;
            continue;
        }
        let mut filter_start = cursor + 1;
        while filter_start < masked.len() && masked[filter_start].is_ascii_whitespace() {
            filter_start += 1;
        }
        let mut filter_end = filter_start;
        while filter_end < masked.len()
            && (masked[filter_end].is_ascii_alphanumeric() || masked[filter_end] == '_')
        {
            filter_end += 1;
        }
        for character in &mut masked[filter_start..filter_end] {
            *character = ' ';
        }
        cursor = filter_end;
    }
    masked.into_iter().collect()
}

/// Blank the test name after `is` / `is not` (`x is defined`): like a filter
/// name, it names a Jinja test, never a variable.
fn mask_test_names(expression: &str) -> String {
    let mut masked = expression.chars().collect::<Vec<_>>();
    let is_word = |characters: &[char], start: usize, word: &str| {
        let end = start + word.len();
        end <= characters.len()
            && characters[start..end].iter().copied().eq(word.chars())
            && (start == 0 || !is_identifier_char(characters[start - 1]))
            && characters
                .get(end)
                .is_none_or(|next| !is_identifier_char(*next))
    };
    let skip_whitespace = |characters: &[char], mut cursor: usize| {
        while cursor < characters.len() && characters[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        cursor
    };
    let mut cursor = 0;
    while cursor < masked.len() {
        if !is_word(&masked, cursor, "is") {
            cursor += 1;
            continue;
        }
        let mut test_start = skip_whitespace(&masked, cursor + 2);
        if is_word(&masked, test_start, "not") {
            test_start = skip_whitespace(&masked, test_start + 3);
        }
        let mut test_end = test_start;
        while test_end < masked.len() && is_identifier_char(masked[test_end]) {
            test_end += 1;
        }
        for character in &mut masked[test_start..test_end] {
            *character = ' ';
        }
        cursor = test_end.max(cursor + 2);
    }
    masked.into_iter().collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn candidate_splitter_uses_the_variable_name_rule() {
        let found = crate::discovery::discover_tokens("{{ a-b.c_d }} {{ é }} {{ x.y1 | upper }}");
        let expected = ["a-b.c_d", "x.y1"]
            .into_iter()
            .map(|name| crate::VariableName::new(name).unwrap())
            .collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn quoted_literals_mask_escaped_quotes_and_keep_outer_identifiers() {
        let expression = r#"outside + 'inner\'quoted' + "also\"quoted" + final"#;
        let masked = super::mask_quoted_literals(expression);
        assert_eq!(
            masked,
            format!("outside + {} + {} + final", " ".repeat(15), " ".repeat(14))
        );
    }
}
