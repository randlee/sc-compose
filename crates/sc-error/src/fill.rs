//! Message templates: the one formatter every error text goes through.

use core::fmt::Display;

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
    expand(template, |name| {
        let slot = names
            .iter()
            .position(|seen| *seen == name)
            .unwrap_or_else(|| {
                names.push(name);
                names.len() - 1
            });
        args.get(slot).map(ToString::to_string)
    })
}

/// Fills `template` binding each name through `params` (the row's order).
pub(crate) fn fill_params(template: &str, params: &[&str], args: &[String]) -> String {
    expand(template, |name| {
        let slot = params.iter().position(|param| *param == name)?;
        args.get(slot).cloned()
    })
}

fn expand<'t>(template: &'t str, mut lookup: impl FnMut(&'t str) -> Option<String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        let name = tail
            .strip_prefix('{')
            .and_then(|inner| inner.split_once('}'))
            .map(|(name, _)| name)
            .filter(|name| is_ident(name));
        if let Some(name) = name {
            if let Some(value) = lookup(name) {
                out.push_str(&value);
            } else {
                out.push_str(MISSING_PREFIX);
                out.push_str(name);
                out.push('>');
            }
            rest = &tail[name.len() + 2..];
        } else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

fn is_ident(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
