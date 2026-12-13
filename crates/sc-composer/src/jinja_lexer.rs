//! Crate-private lexical boundaries shared by Jinja source inspections.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagKind {
    Comment,
    Variable,
    Block,
}

pub(crate) struct Tag {
    pub(crate) kind: TagKind,
    pub(crate) open: usize,
    pub(crate) end: usize,
}

pub(crate) fn quoted_close(text: &str, start: usize, close: &str) -> Option<usize> {
    let mut quote = None;
    let mut escaped = false;
    for (offset, ch) in text.get(start..)?.char_indices() {
        let index = start + offset;
        if let Some(delimiter) = quote {
            if ch == delimiter && !escaped {
                quote = None;
            }
            escaped = ch == '\\' && !escaped;
        } else {
            if matches!(ch, '\'' | '"') && !escaped {
                quote = Some(ch);
            } else if text[index..].starts_with(close) {
                return Some(index + close.len());
            }
            escaped = ch == '\\' && !escaped;
        }
    }
    None
}

pub(crate) fn keyword(content: &str) -> Option<&str> {
    content
        .trim()
        .trim_matches(['-', '+'])
        .split_whitespace()
        .next()
}

pub(crate) fn tag_at(source: &str, open: usize) -> Option<Tag> {
    let rest = source.get(open..)?;
    let (kind, close) = [
        ("{#", TagKind::Comment, "#}"),
        ("{{", TagKind::Variable, "}}"),
        ("{%", TagKind::Block, "%}"),
    ]
    .into_iter()
    .find_map(|(prefix, kind, close)| rest.starts_with(prefix).then_some((kind, close)))?;
    let start = open + 2;
    let end = if kind == TagKind::Comment {
        start + source[start..].find(close)? + close.len()
    } else {
        quoted_close(source, start, close)?
    };
    Some(Tag { kind, open, end })
}

pub(crate) fn next_tag(source: &str, cursor: usize) -> Option<Tag> {
    let rest = source.get(cursor..)?;
    let offset = ["{#", "{{", "{%"]
        .into_iter()
        .filter_map(|open| rest.find(open))
        .min()?;
    tag_at(source, cursor + offset)
}

// Raw bodies are literal text: quotes in that body do not mask endraw tags.
pub(crate) fn raw_end(source: &str, mut cursor: usize) -> Option<usize> {
    while let Some(offset) = source.get(cursor..)?.find("{%") {
        let start = cursor + offset + 2;
        let close = start + source[start..].find("%}")?;
        if source[start..close].trim().trim_matches(['-', '+']).trim() == "endraw" {
            return Some(close + 2);
        }
        cursor = close + 2;
    }
    None
}

pub(crate) fn next_rendering_tag(source: &str, mut cursor: usize) -> Option<Tag> {
    while let Some(tag) = next_tag(source, cursor) {
        cursor = tag.end;
        if tag.kind == TagKind::Comment {
            continue;
        }
        if tag.kind == TagKind::Block && keyword(&source[tag.open + 2..tag.end - 2]) == Some("raw")
        {
            cursor = raw_end(source, tag.end)?;
            continue;
        }
        return Some(tag);
    }
    None
}
