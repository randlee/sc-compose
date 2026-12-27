//! Message templates: the one formatter every error text goes through.

use core::fmt::{self, Display, Write};

/// Marker text written for a placeholder that has no argument.
const MISSING_PREFIX: &str = "<missing:";

/// Fills `{name}` placeholders in `template` from `args`; never panics.
///
/// A placeholder is `{` + an ASCII identifier (`[A-Za-z_][A-Za-z0-9_]*`) + `}`.
/// Distinct names are bound to `args` by order of first appearance, and a
/// repeated name reuses its argument. `{{` and `}}` produce a literal brace.
/// Any other brace text (`{}`, `{a b}`, an unclosed `{`, a lone `}`) is copied
/// unchanged. A placeholder with no argument renders as `<missing:name>`;
/// arguments beyond the last placeholder are ignored.
///
/// # Examples
///
/// ```
/// use sc_error::fill;
/// assert_eq!(fill("{a} then {b}", &[&1, &"two"]), "1 then two");
/// assert_eq!(fill("{a} {b}", &[&1]), "1 <missing:b>");
/// assert_eq!(fill("{{a}}", &[&1]), "{a}");
/// ```
#[must_use]
pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut names: Vec<&str> = Vec::new();
    let mut out = String::with_capacity(template.len());
    let _ = expand(&mut out, template, |name| {
        let slot = names
            .iter()
            .position(|seen| *seen == name)
            .unwrap_or_else(|| {
                names.push(name);
                names.len() - 1
            });
        args.get(slot).copied()
    });
    out
}

/// True when `template` is its own rendering: no placeholder and no doubled brace.
pub(crate) fn is_literal(template: &str) -> bool {
    next_placeholder(template.as_bytes(), 0).is_none()
        && !template.contains("{{")
        && !template.contains("}}")
}

/// Writes `template` to `out`; `lookup` finds a named value.
pub(crate) fn expand<'t, 'a>(
    out: &mut dyn Write,
    template: &'t str,
    mut lookup: impl FnMut(&'t str) -> Option<&'a dyn Display>,
) -> fmt::Result {
    let mut from = 0;
    while let Some((start, end)) = next_placeholder(template.as_bytes(), from) {
        unescape(out, &template[from..start - 1])?;
        let name = &template[start..end];
        match lookup(name) {
            Some(value) => write!(out, "{value}")?,
            None => write!(out, "{MISSING_PREFIX}{name}>")?,
        }
        from = end + 1;
    }
    unescape(out, &template[from..])
}

/// Writes `text` with each doubled brace as one.
fn unescape(out: &mut dyn Write, mut text: &str) -> fmt::Result {
    while let Some(at) = text.find("{{").into_iter().chain(text.find("}}")).min() {
        out.write_str(&text[..=at])?;
        text = &text[at + 2..];
    }
    out.write_str(text)
}

/// Byte range of the next placeholder name in `text` at or after `from`.
pub(crate) const fn next_placeholder(text: &[u8], from: usize) -> Option<(usize, usize)> {
    let mut at = from;
    while at < text.len() {
        let byte = text[at];
        if (byte == b'{' || byte == b'}') && at + 1 < text.len() && text[at + 1] == byte {
            at += 2;
            continue;
        }
        if byte == b'{' {
            let mut end = at + 1;
            while end < text.len()
                && (text[end] == b'_'
                    || text[end].is_ascii_alphabetic()
                    || (end > at + 1 && text[end].is_ascii_digit()))
            {
                end += 1;
            }
            if end > at + 1 && end < text.len() && text[end] == b'}' {
                return Some((at + 1, end));
            }
        }
        at += 1;
    }
    None
}
