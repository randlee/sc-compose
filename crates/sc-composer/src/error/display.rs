use std::error::Error as StdError;
use std::fmt::{Display, Write};

use crate::Diagnostic;

pub(super) type BoxedError = Box<dyn StdError + Send + Sync + 'static>;

pub(super) fn format_diagnostic_message(diagnostic: &Diagnostic) -> String {
    let mut parts = vec![format!(
        "{}: {}",
        diagnostic.code.as_str(),
        diagnostic.message
    )];
    if let Some(path) = &diagnostic.path {
        let location = match (diagnostic.line, diagnostic.column) {
            (Some(line), Some(column)) => format!("{}:{line}:{column}", path.display()),
            _ => path.display().to_string(),
        };
        parts.push(format!("location={location}"));
    }
    if !diagnostic.include_chain.is_empty() {
        parts.push(format!(
            "include_chain={}",
            diagnostic
                .include_chain
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(" -> ")
        ));
    }
    parts.join(" | ")
}

pub(crate) fn append_source_chain(message: &mut String, error: &dyn StdError) {
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
}

/// Fill a message template: each `{N}` takes the `Display` text of argument
/// `N` in a single pass, so substituted text is never re-scanned.
///
/// # Panics
/// Panics when a placeholder is not a valid argument index; templates are
/// crate constants.
#[doc(hidden)]
#[must_use]
pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((head, tail)) = rest.split_once('{') {
        let (index, after) = tail.split_once('}').expect("placeholder is closed");
        out.push_str(head);
        write!(
            out,
            "{}",
            args[index.parse::<usize>().expect("placeholder is an index")]
        )
        .expect("writing to a String cannot fail");
        rest = after;
    }
    out + rest
}
