//! Render error locations and source-chain preservation.
use std::error::Error as StdError;
use std::fmt;
use std::path::Path;

use crate::include::{ExpandedTemplate, SourceLocation};
use crate::{ComposeError, ConfiningRoot, RenderLocation};

/// The nested sources of an engine error whose own text and site the error already carries.
#[derive(Debug)]
struct EngineCause(minijinja::Error);

impl fmt::Display for EngineCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .source()
            .map_or(Ok(()), |source| write!(f, "{source}"))
    }
}
impl StdError for EngineCause {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.0.source().and_then(StdError::source)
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
    // The message is the engine's text and the site lives in `RenderLocation`; only the engine
    // error's nested sources stay as causes.
    let mut error = sc_error::Error::from_code(code, &message).with_message(message);
    if engine.kind() == minijinja::ErrorKind::TemplateNotFound {
        error = error.with_hint(crate::messages::FILE_INCLUDE_HINT);
    }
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
        let error = error.with_detail(RenderLocation {
            template_name: Some(template_name.to_owned()),
            line: Some(line),
            column,
            line_text: Some(line_text.to_owned()),
            source: None,
            pass_input_path: None,
            pass: None,
        });
        return match engine.source() {
            Some(_) => error.with_source(EngineCause(engine)),
            None => error,
        };
    }
    error.with_source(engine)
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
    let error = error.with_detail(crate::IncludeChain(source.include_chain.clone()));
    detail.line = Some(source.line);
    detail.line_text = expanded
        .source_texts
        .get(&source.path)
        .and_then(|text| {
            source
                .line
                .checked_sub(1)
                .and_then(|i| text.split_inclusive('\n').nth(i))
        })
        .map(str::to_owned)
        .or(detail.line_text);
    detail.source = Some(source);
    error.with_detail(detail)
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
    error.with_detail(detail)
}

/// The `file:line` where a render error occurred, printed once after its message: the
/// relocated source once located, else the engine's own template name and line.
#[must_use]
pub fn render_site(error: &ComposeError) -> Option<String> {
    site(error.detail::<RenderLocation>()?)
}

pub(crate) fn site(location: &RenderLocation) -> Option<String> {
    let (name, line) = (location.template_name.as_deref()?, location.line?);
    Some(match location.pass {
        Some(pass) => sc_error::fill(crate::messages::OF_THE_PASS, &[&name, &line, &pass]),
        None => format!("{name}:{line}"),
    })
}

#[cfg(test)]
mod tests {
    use crate::{Renderer, codes};
    use std::error::Error as _;

    #[test]
    fn render_error_message_is_row_message() {
        let error = Renderer::new()
            .render_named("inline", "{{ broken", ())
            .unwrap_err();
        assert_eq!(error.code(), codes::ERR_RENDER_TEMPLATE);
        assert_eq!(error.to_string(), error.message());
    }

    #[test]
    fn render_location_survives_relocation() {
        let error = Renderer::new()
            .render_named("inline", "{{ broken", ())
            .unwrap_err();
        let before = error.detail::<crate::RenderLocation>().unwrap().clone();
        assert!(error.source().is_none(), "the engine text is the message");
        let error = super::in_pass_input(error, 2, None);
        let after = error.detail::<crate::RenderLocation>().unwrap();
        assert_eq!(after.template_name.as_deref(), Some("inline"));
        assert_eq!(after.line, before.line);
        assert_eq!(after.column, before.column);
        assert_eq!(after.pass, Some(2));
        assert_eq!(
            super::render_site(&error).as_deref(),
            Some("inline:1 of the pass 2 input")
        );
    }

    #[test]
    fn raised_error_nested_source_survives_two_relocations() {
        let error = Renderer::new()
            .render_named("inline", "{{ raise_exception('stop') }}", ())
            .unwrap_err();
        let error = super::in_pass_input(super::in_pass_input(error, 2, None), 3, None);
        assert_eq!(
            error.detail::<crate::RenderLocation>().unwrap().pass,
            Some(3)
        );
        let cause = error.source().unwrap();
        assert_eq!(cause.to_string(), "template raised an exception");
        assert!(cause.source().is_none());
    }

    #[test]
    fn unbound_variable_is_render_class() {
        let error = Renderer::new()
            .refusing_undefined()
            .render_named("inline", "{{ missing }}", ())
            .unwrap_err();
        assert_eq!(error.code(), codes::ERR_VAL_UNBOUND_VARIABLE);
        assert_eq!(error.class(), codes::RENDER);
    }
}
