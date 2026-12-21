//! Render error locations and source-chain preservation.
use std::error::Error as StdError;
use std::fmt;
use std::path::Path;

use crate::include::{ExpandedTemplate, SourceLocation};
use crate::{ComposeError, ConfiningRoot, RenderLocation};

#[derive(Debug)]
pub(crate) struct RenderCause {
    original: ComposeError,
    rewritten: String,
}

impl fmt::Display for RenderCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.rewritten)
    }
}
impl StdError for RenderCause {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.original.source().and_then(|source| {
            source
                .downcast_ref::<Self>()
                .map_or_else(|| source.source(), Self::source)
        })
    }
}

pub(crate) fn coded_engine_error(
    engine: minijinja::Error,
    code: sc_error::Code,
    message: String,
    template_name: &str,
    source: &str,
) -> ComposeError {
    let line = engine.line();
    let offset = engine.range().map(|range| range.start);
    // The message is sc-compose's own text; the location lives in `RenderLocation` and the
    // engine error stays as the source.
    let mut error = sc_error::Error::from_code(code, &message)
        .with_message(message)
        .with_source(engine);
    if let Some((line, line_text)) = line.and_then(|line| {
        line.checked_sub(1)
            .and_then(|index| source.split_inclusive('\n').nth(index))
            .map(|text| (line, text))
    }) {
        let line_start = source
            .split_inclusive('\n')
            .take(line - 1)
            .map(str::len)
            .sum::<usize>();
        let column = offset
            .and_then(|offset| offset.checked_sub(line_start))
            .and_then(|within| line_text.get(..within))
            .map(|prefix| prefix.chars().count() + 1);
        error = error.with_detail(RenderLocation {
            template_name: Some(template_name.to_owned()),
            line: Some(line),
            column,
            line_text: Some(line_text.to_owned()),
            source: None,
            pass_input_path: None,
            pass: None,
        });
    }
    error
}

pub(crate) fn located(
    error: ComposeError,
    expanded: &ExpandedTemplate,
    root: &ConfiningRoot,
    locate: impl FnOnce(usize, Option<usize>) -> Option<(SourceLocation, Option<usize>)>,
) -> ComposeError {
    let Some(mut detail) = error.detail::<RenderLocation>().cloned() else {
        return error;
    };
    let Some(line) = detail.line else {
        return error;
    };
    let expanded_line = line
        .checked_sub(1)
        .and_then(|i| expanded.text.split_inclusive('\n').nth(i));
    let column = detail
        .column
        .filter(|_| expanded_line == detail.line_text.as_deref());
    let Some((source, column)) = locate(line, column) else {
        return error;
    };
    detail.column = column;
    detail.template_name = Some(
        source
            .path
            .strip_prefix(root.as_path())
            .unwrap_or(&source.path)
            .display()
            .to_string(),
    );
    detail.line = Some(source.line);
    detail.source = Some(source);
    relocate(error, detail)
}

pub(crate) fn in_pass_input(
    error: ComposeError,
    pass: u8,
    template_path: Option<&Path>,
) -> ComposeError {
    let Some(mut detail) = error.detail::<RenderLocation>().cloned() else {
        return error;
    };
    if detail.template_name.is_none() || detail.line.is_none() {
        return error;
    }
    detail.pass = Some(pass);
    detail.pass_input_path = template_path.map(Path::to_owned);
    relocate(error, detail)
}

/// The `file:line` where a render error occurred, printed once after its message: the
/// relocated source once located, else the engine's own template name and line.
#[must_use]
pub fn render_site(error: &ComposeError) -> Option<String> {
    site(error.detail::<RenderLocation>()?)
}

fn site(location: &RenderLocation) -> Option<String> {
    let (name, line) = (location.template_name.as_deref()?, location.line?);
    Some(match location.pass {
        Some(pass) => sc_error::fill(crate::messages::OF_THE_PASS, &[&name, &line, &pass]),
        None => format!("{name}:{line}"),
    })
}

/// Whether a link of a render error's chain is the engine's own error, whose text and location
/// the message and [`render_site`] replace.
#[must_use]
pub fn is_render_engine_cause(link: &(dyn StdError + 'static)) -> bool {
    link.is::<RenderCause>() || link.is::<minijinja::Error>()
}

/// Replaces the error's location with `location`, and the engine's own location in its cause.
pub(crate) fn relocate(error: ComposeError, location: RenderLocation) -> ComposeError {
    let old = error.detail::<RenderLocation>().and_then(site);
    let (Some(old), Some(new), Some(cause)) = (old, site(&location), error.source()) else {
        return error;
    };
    let rewritten = replace_engine_location(&cause.to_string(), &old, &new);
    let cause = RenderCause {
        original: error.clone(),
        rewritten,
    };
    error.with_detail(location).with_source(cause)
}

fn replace_engine_location(message: &str, old: &str, replacement: &str) -> String {
    let needle = format!("{old})");
    let found = message
        .rmatch_indices(&needle)
        .map(|(start, _)| start)
        .find(|&start| {
            let before = &message[..start];
            before.ends_with('(') || before.ends_with("(in ")
        });
    match found {
        Some(start) => format!(
            "{}{replacement}){}",
            &message[..start],
            &message[start + needle.len()..]
        ),
        None => message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use crate::{Renderer, TemplateEscapeMode, codes};
    use std::error::Error as _;

    #[test]
    fn render_error_message_is_row_message() {
        let error = Renderer::new()
            .render_named("inline", "{{ broken", ())
            .unwrap_err();
        assert_eq!(error.code(), Some(codes::ERR_RENDER_TEMPLATE));
        assert_eq!(error.to_string(), error.message());
    }

    #[test]
    fn render_location_survives_relocation() {
        let error = Renderer::new()
            .render_named("inline", "{{ broken", ())
            .unwrap_err();
        let before = error.detail::<crate::RenderLocation>().unwrap().clone();
        let error = super::relocate(error, moved(&before));
        let after = error.detail::<crate::RenderLocation>().unwrap();
        assert_eq!(after.template_name.as_deref(), Some("source.j2"));
        assert_eq!(after.line, Some(7));
        assert_eq!(after.column, before.column);
        assert!(!error.message().contains("source.j2"));
        assert_eq!(super::render_site(&error).as_deref(), Some("source.j2:7"));
        assert!(error.source().unwrap().to_string().contains("source.j2:7"));
    }

    fn moved(before: &crate::RenderLocation) -> crate::RenderLocation {
        crate::RenderLocation {
            template_name: Some("source.j2".to_owned()),
            line: Some(7),
            ..before.clone()
        }
    }

    #[test]
    fn relocated_engine_cause_is_not_duplicated_after_repeated_relocation() {
        let error = Renderer::new()
            .render_named("inline", "{{ broken", ())
            .unwrap_err();
        let location = moved(error.detail::<crate::RenderLocation>().unwrap());
        let error = super::relocate(error, location.clone());
        for error in [error.clone(), super::relocate(error, location)] {
            let cause = error.source().unwrap();
            assert!(cause.to_string().contains("source.j2:7"));
            assert!(
                cause.source().is_none(),
                "duplicate engine error in cause chain"
            );
        }
    }

    #[test]
    fn unbound_variable_is_render_class() {
        let error = Renderer::new()
            .refusing_undefined()
            .render_named("inline", "{{ missing }}", ())
            .unwrap_err();
        assert_eq!(error.code(), Some(codes::ERR_VAL_UNBOUND_VARIABLE));
        assert_eq!(error.class(), codes::RENDER);
    }

    #[test]
    fn with_delimiters_error_is_uncoded_render() {
        let error = Renderer::with_delimiters(
            "",
            "",
            TemplateEscapeMode::Json(crate::JsonEscapeMode::Auto),
        )
        .unwrap_err();
        assert_eq!(error.code(), None);
        assert_eq!(error.class(), codes::RENDER);
        assert!(error.source().is_some());
    }
}
