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
        let remainder = &source[search_start..];
        let variable = remainder.find("{{");
        let comment = remainder.find("{#");
        let statement = remainder.find("{% ").or_else(|| remainder.find("{%"));
        if variable.is_none() && comment.is_none() && statement.is_none() {
            return None;
        }

        let variable_offset = variable.map(|offset| search_start + offset);
        let comment_offset = comment.map(|offset| search_start + offset);
        let statement_offset = statement.map(|offset| search_start + offset);
        let next = [variable_offset, comment_offset, statement_offset]
            .into_iter()
            .flatten()
            .min()?;

        if Some(next) == comment_offset {
            let end = source[next + 2..].find("#}")?;
            search_start = next + 2 + end + 2;
            continue;
        }

        if Some(next) == statement_offset {
            let end = source[next + 2..].find("%}")?;
            let statement_text = source[next + 2..next + 2 + end].trim();
            if statement_text == "raw" {
                let raw_end = source[next + 2 + end + 2..].find("{% endraw %}")?;
                search_start = next + 2 + end + 2 + raw_end + "{% endraw %}".len();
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

#[derive(Default)]
struct QuoteState {
    quote: Option<char>,
    escaped: bool,
}

impl QuoteState {
    fn consume(&mut self, character: char) -> bool {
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
