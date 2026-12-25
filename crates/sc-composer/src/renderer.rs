//! Template renderer wrapper.

use crate::messages::{UNDEFINED_VALUE, UNDEFINED_VARIABLE};
use std::collections::BTreeMap;
use std::error::Error as _;
use std::fmt::Write as _;

use minijinja::value::ValueKind;
use minijinja::{
    AutoEscape, Environment, Error, Output, State, Value as JinjaValue, escape_formatter,
};
use serde::Serialize;
use serde_json::Value;

use crate::render_error::coded_engine_error;
use crate::{ComposeError, codes, template_content_extension};

const XML_REPLACEMENT_NCR: &str = "&#xfffd;";

crate::wire_enum! {
    /// JSON interpolation policy selected for a template render.
    #[derive(Hash)]
    pub enum JsonEscapeMode {
        /// Escape a string's contents without adding quotes already present in the
        /// manually quoted legacy source shape.
        Legacy = "legacy",
        /// Render complete JSON values, including string delimiters.
        Auto = "auto",
    }
}

/// Output escaping policy selected by the caller for a template render.
///
/// The renderer only consumes this opaque policy. Callers remain responsible
/// for deciding which policy applies to a particular template path or
/// application-specific format.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TemplateEscapeMode {
    /// Apply the requested JSON interpolation policy to JSON templates.
    Json(JsonEscapeMode),
    /// Apply TOML basic-string escaping to TOML templates.
    Toml,
}

/// Resolve JSON interpolation mode using CLI override, root frontmatter, and
/// the 1.4.1-compatible `auto` default, in that order.
#[must_use]
pub const fn resolve_json_escape_mode(
    cli_override: Option<JsonEscapeMode>,
    frontmatter_mode: Option<JsonEscapeMode>,
) -> JsonEscapeMode {
    match (cli_override, frontmatter_mode) {
        (Some(mode), _) | (None, Some(mode)) => mode,
        (None, None) => JsonEscapeMode::Auto,
    }
}

/// Additional named templates that the main template may extend or include.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NamedTemplateAsset {
    /// Stable template identifier used for loader lookups.
    pub template_name: String,
    /// Template body associated with the identifier.
    pub template_text: String,
}

/// Request for rendering template text that the caller already loaded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LoadedTemplateRequest {
    /// Stable template identifier used for diagnostics and template naming.
    pub template_name: String,
    /// Pre-loaded template text to render.
    pub template_text: String,
    /// Render context supplied by the caller.
    pub context: BTreeMap<String, Value>,
    /// Additional named templates the main template may extend or include.
    #[serde(default)]
    pub supporting_templates: Vec<NamedTemplateAsset>,
}

/// Artifact returned by the pre-loaded template render path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RenderedArtifact {
    /// Final rendered output text.
    pub rendered: String,
    /// Stable template identifier used during rendering.
    pub template_name: String,
}

/// Pure template-engine wrapper used by composition entry points.
#[derive(Debug)]
pub struct Renderer {
    env: Environment<'static>,
}

/// Whether templates of this name escape markup.
pub(crate) fn escapes_markup(path: &std::path::Path) -> bool {
    matches!(
        auto_escape_callback(&path.to_string_lossy(), TemplateEscapeMode::Toml),
        AutoEscape::Custom("sc-compose-html")
    )
}

fn auto_escape_callback(name: &str, escape_mode: TemplateEscapeMode) -> AutoEscape {
    match template_content_extension(name) {
        Some(extension)
            if ["html", "htm", "xml", "xhtml"]
                .iter()
                .any(|format| extension.eq_ignore_ascii_case(format)) =>
        {
            AutoEscape::Custom("sc-compose-html")
        }
        Some(extension) if extension.eq_ignore_ascii_case("json") => match escape_mode {
            TemplateEscapeMode::Json(JsonEscapeMode::Legacy) => {
                AutoEscape::Custom("sc-compose-json-legacy")
            }
            TemplateEscapeMode::Json(JsonEscapeMode::Auto) | TemplateEscapeMode::Toml => {
                AutoEscape::Json
            }
        },
        Some(extension)
            if extension.eq_ignore_ascii_case("toml")
                && matches!(escape_mode, TemplateEscapeMode::Toml) =>
        {
            AutoEscape::Custom("sc-compose-toml")
        }
        _ => AutoEscape::None,
    }
}

fn cdata_escape_filter(value: &str) -> JinjaValue {
    // Split CDATA before the terminating `]]>`; mark the result safe so the
    // XML formatter does not entity-escape the reopened `<![CDATA[>` tag.
    JinjaValue::from_safe_string(value.replace("]]>", "]]]]><![CDATA[>"))
}

fn turtle_escape_filter(value: &str) -> String {
    escape_string_contents(value, false)
}

fn md_table_safe_filter(value: &str) -> String {
    value.replace('|', "\\|").replace(['\n', '\r'], " ")
}

pub(crate) fn xml_char_safe_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' => {
                escaped.push_str(XML_REPLACEMENT_NCR);
            }
            _ => escaped.push(character),
        }
    }
    escaped
}

fn xml_char_safe_filter(value: &str) -> JinjaValue {
    JinjaValue::from_safe_string(xml_char_safe_string(value))
}

fn frontmatter_safe_filter(value: &str) -> JinjaValue {
    let escaped = value
        .split('\n')
        .map(|line| {
            let replacement = match line.trim() {
                "---" => Some(("---", r"\-\-\-")),
                "..." => Some(("...", r"\.\.\.")),
                _ => None,
            };
            replacement.map_or_else(
                || line.to_owned(),
                |(delimiter, escaped_delimiter)| {
                    let delimiter_start = line
                        .find(delimiter)
                        .expect("trimmed delimiter must occur in the source line");
                    let delimiter_end = delimiter_start + delimiter.len();
                    format!(
                        "{}{}{}",
                        &line[..delimiter_start],
                        escaped_delimiter,
                        &line[delimiter_end..]
                    )
                },
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    JinjaValue::from_safe_string(escaped)
}

fn yaml_safe_filter(value: &str) -> String {
    format!("\"{}\"", escape_string_contents(value, true))
}

fn toml_string_contents(value: &JinjaValue) -> String {
    let rendered = value
        .as_str()
        .map_or_else(|| value.to_string(), ToOwned::to_owned);
    escape_string_contents(&rendered, true)
}

fn escape_string_contents(rendered: &str, all_controls: bool) -> String {
    let mut escaped = String::with_capacity(rendered.len());
    for character in rendered.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\u{0008}' if all_controls => escaped.push_str("\\b"),
            '\t' => escaped.push_str("\\t"),
            '\n' => escaped.push_str("\\n"),
            '\u{000c}' if all_controls => escaped.push_str("\\f"),
            '\r' => escaped.push_str("\\r"),
            character if all_controls && character.is_control() => {
                write!(escaped, "\\u{:04X}", character as u32)
                    .expect("writing to a String cannot fail");
            }
            character => escaped.push(character),
        }
    }
    escaped
}

fn json_string_contents(value: &JinjaValue) -> String {
    let value = value.as_str().map_or_else(
        || serde_json::to_string(value).unwrap_or_else(|_| value.to_string()),
        ToOwned::to_owned,
    );
    let encoded =
        serde_json::to_string(&value).expect("serializing a Rust string to JSON cannot fail");
    encoded
        .strip_prefix('"')
        .and_then(|encoded| encoded.strip_suffix('"'))
        .unwrap_or_default()
        .to_owned()
}

fn format_sc_compose_markup(
    out: &mut Output<'_>,
    state: &State<'_, '_>,
    value: &JinjaValue,
) -> Result<(), Error> {
    let value = if value.is_none() {
        &JinjaValue::UNDEFINED
    } else {
        value
    };
    if state.auto_escape() != AutoEscape::Custom("sc-compose-html") {
        if state.auto_escape() == AutoEscape::Custom("sc-compose-json-legacy") {
            return out
                .write_str(&json_string_contents(value))
                .map_err(Error::from);
        }
        if state.auto_escape() == AutoEscape::Custom("sc-compose-toml") {
            if value.is_safe() {
                return out
                    .write_str(value.as_str().unwrap_or_default())
                    .map_err(Error::from);
            }
            return out
                .write_str(&toml_string_contents(value))
                .map_err(Error::from);
        }
        return escape_formatter(out, state, value);
    }
    if value.is_safe() {
        return out
            .write_str(value.as_str().unwrap_or_default())
            .map_err(Error::from);
    }

    let rendered = value
        .as_str()
        .map_or_else(|| value.to_string(), ToOwned::to_owned);
    if !state
        .get_temp(EXPLICIT_ESCAPE)
        .is_some_and(|on| on.is_true())
        && contains_markup(&rendered)
    {
        let hits = markup_hits(state);
        state.set_temp(MARKUP_HITS, JinjaValue::from(hits + 1));
        if state.lookup(MARKUP_PROBE) == Some(JinjaValue::from(hits)) {
            return Err(Error::new(
                minijinja::ErrorKind::BadEscape,
                "markup was escaped",
            ));
        }
    }
    out.write_str(&xml_char_safe_string(&rendered))
        .map_err(Error::from)
}

const EXPLICIT_ESCAPE: &str = "sc-compose-explicit-escape";
const MARKUP_HITS: &str = "sc-compose-markup-hits";
const MARKUP_PROBE: &str = "__sc_compose_markup_probe";
/// Bounds the extra renders that locate escaped markup.
const MARKUP_PROBES: usize = 20;

fn markup_hits(state: &State<'_, '_>) -> usize {
    state
        .get_temp(MARKUP_HITS)
        .and_then(|hits| usize::try_from(hits).ok())
        .unwrap_or(0)
}

/// A closing tag, a self-closing tag or a character reference; `<path>` placeholders are text.
fn contains_markup(text: &str) -> bool {
    let opens = |part: &str, open: &str| {
        part.split(open)
            .skip(1)
            .any(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()))
    };
    let closed = text.rsplit_once('>').map_or("", |(before, _)| before);
    opens(closed, "</")
        || closed
            .split('>')
            .any(|tag| tag.ends_with('/') && opens(tag, "<"))
        || text.split('&').skip(1).any(|rest| {
            let body = rest.trim_start_matches('#');
            let end = body.trim_start_matches(|c: char| c.is_ascii_alphanumeric());
            end.len() < body.len() && end.starts_with(';')
        })
}

/// `| e` states that escaping is intended, so it never counts as escaped markup.
fn explicit_escape_filter(state: &State<'_, '_>, value: &JinjaValue) -> Result<JinjaValue, Error> {
    state.set_temp(EXPLICIT_ESCAPE, JinjaValue::from(true));
    let escaped = minijinja::filters::escape(state, value);
    state.set_temp(EXPLICIT_ESCAPE, JinjaValue::UNDEFINED);
    escaped
}

fn map_get_unknown_method_callback(
    _state: &State<'_, '_>,
    value: &JinjaValue,
    method: &str,
    args: &[JinjaValue],
) -> Result<JinjaValue, Error> {
    if value.kind() != ValueKind::Map || method != "get" || !(1..=2).contains(&args.len()) {
        return Err(Error::from(minijinja::ErrorKind::UnknownMethod));
    }

    let found = value.get_item(&args[0])?;
    if !found.is_undefined() {
        Ok(found)
    } else if args.len() == 2 {
        Ok(args[1].clone())
    } else {
        Ok(JinjaValue::UNDEFINED)
    }
}

#[derive(Debug)]
struct RaisedException;

impl std::fmt::Display for RaisedException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("template raised an exception")
    }
}

impl std::error::Error for RaisedException {}

#[derive(Debug)]
struct RaiseException;

impl minijinja::value::Object for RaiseException {
    fn call(
        self: &std::sync::Arc<Self>,
        _state: &State<'_, '_>,
        args: &[JinjaValue],
    ) -> Result<JinjaValue, Error> {
        let (message,): (String,) = minijinja::value::from_args(args)?;
        Err(Error::new(minijinja::ErrorKind::InvalidOperation, message)
            .with_source(RaisedException))
    }

    fn render(
        self: &std::sync::Arc<Self>,
        _formatter: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        Ok(())
    }

    fn is_true(self: &std::sync::Arc<Self>) -> bool {
        false
    }
}

fn configure_environment(env: &mut Environment<'static>, escape_mode: TemplateEscapeMode) {
    env.add_global("raise_exception", JinjaValue::from_object(RaiseException));
    env.set_trim_blocks(true);
    env.set_lstrip_blocks(true);
    // Keep sc-compose's historical extension policy when Minijinja's `json`
    // feature is enabled. JSON/YAML/JS templates are text outputs, not HTML.
    env.set_auto_escape_callback(move |name| auto_escape_callback(name, escape_mode));
    env.set_formatter(format_sc_compose_markup);
    env.add_filter("e", explicit_escape_filter);
    env.add_filter("escape", explicit_escape_filter);
    env.add_filter("cdata_escape", cdata_escape_filter);
    env.add_filter("turtle_escape", turtle_escape_filter);
    env.add_filter("md_table_safe", md_table_safe_filter);
    env.add_filter("xml_char_safe", xml_char_safe_filter);
    env.add_filter("frontmatter_safe", frontmatter_safe_filter);
    env.add_filter("yaml_safe", yaml_safe_filter);
    env.set_unknown_method_callback(map_get_unknown_method_callback);
}

impl Renderer {
    /// Create a renderer with the default environment options.
    #[must_use]
    pub fn new() -> Self {
        Self::with_json_escape_mode(JsonEscapeMode::Auto)
    }

    fn try_with_escape_mode(
        escape_mode: TemplateEscapeMode,
        configure: impl FnOnce(&mut Environment<'static>) -> Result<(), ComposeError>,
    ) -> Result<Self, ComposeError> {
        let mut env = Environment::new();
        configure_environment(&mut env, escape_mode);
        configure(&mut env)?;
        Ok(Self { env })
    }

    /// Create a renderer using the requested JSON interpolation mode.
    ///
    /// # Panics
    ///
    /// Panics only if the renderer's built-in configuration becomes invalid.
    #[must_use]
    pub fn with_json_escape_mode(json_escape_mode: JsonEscapeMode) -> Self {
        Self::try_with_escape_mode(TemplateEscapeMode::Json(json_escape_mode), |_| Ok(()))
            .expect("default renderer options must stay valid")
    }

    /// Create a renderer with non-default variable delimiters and an explicit
    /// caller-selected escaping policy.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError`] when `open` or `close` are not valid delimiter
    /// tokens accepted by the underlying template engine.
    pub fn with_delimiters(
        open: &str,
        close: &str,
        escape_mode: TemplateEscapeMode,
    ) -> Result<Self, ComposeError> {
        let probe = ('a'..='z')
            .find(|letter| !open.contains(*letter) && !close.contains(*letter))
            .map(|letter| (format!("{open} {letter} {close}"), letter.to_string()));
        let given = format!("{open:?}, {close:?}");
        let (open, close) = (open.to_owned(), close.to_owned());
        let argument = || sc_error::Error::argument("delimiters", "valid delimiter tokens", &given);
        let invalid = |error: minijinja::Error| argument().with_source(error);
        Self::try_with_escape_mode(escape_mode, |env| {
            let syntax = minijinja::syntax::SyntaxConfig::builder()
                .variable_delimiters(open, close)
                .build()
                .map_err(invalid)?;
            env.set_syntax(syntax);
            // The engine decides what a delimiter pair is: the pair must render one expression.
            let Some((template, name)) = &probe else {
                return Ok(());
            };
            let rendered = env
                .render_str(template, std::collections::BTreeMap::from([(name, "ok")]))
                .map_err(invalid)?;
            if rendered != "ok" {
                return Err(argument()
                    .with_source(format!("the delimiters rendered {rendered:?}, not \"ok\"")));
            }
            Ok(())
        })
    }

    /// Refuse to print an undefined value instead of rendering it empty.
    ///
    /// Tests such as `{% if name %}` and `name is defined` still see an
    /// undefined value as false. The default renderer stays lenient.
    #[must_use]
    pub fn refusing_undefined(mut self) -> Self {
        self.env
            .set_undefined_behavior(minijinja::UndefinedBehavior::SemiStrict);
        self
    }

    /// Render a template string with the provided serializable context.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError`] when template parsing or rendering fails.
    pub fn render<T: serde::Serialize>(
        &self,
        template: &str,
        context: T,
    ) -> Result<String, ComposeError> {
        self.render_named("inline", template, context)
    }

    /// Render a template string with an explicit template name.
    ///
    /// # Errors
    ///
    /// Returns [`ComposeError`] when template parsing or rendering fails.
    pub fn render_named<T: serde::Serialize>(
        &self,
        template_name: &str,
        template: &str,
        context: T,
    ) -> Result<String, ComposeError> {
        self.render_counted(template_name, template, context)
            .map(|(rendered, _)| rendered)
    }

    /// Render, and count the values whose markup was escaped.
    fn render_counted<T: serde::Serialize>(
        &self,
        template_name: &str,
        source: &str,
        context: T,
    ) -> Result<(String, usize), ComposeError> {
        let template = self
            .env
            .template_from_named_str(template_name, source)
            .map_err(|error| located_template_error(error, template_name, source))?;
        let rendered = template.render_captured(context).map_err(|error| {
            if error.kind() != minijinja::ErrorKind::UndefinedError {
                let (code, message) = classify_render_error(&error);
                return coded_engine_error(error, code, message, template_name, source);
            }
            // Name the expression that printed the undefined value.
            let expression = error
                .range()
                .and_then(|range| template.source().get(range))
                .map(str::trim);
            let message = match expression {
                Some(expression) => sc_error::fill(UNDEFINED_VARIABLE, &[&expression]),
                None => UNDEFINED_VALUE.to_owned(),
            };
            coded_engine_error(
                error,
                codes::ERR_VAL_UNBOUND_VARIABLE,
                message,
                template_name,
                source,
            )
            .with_class(codes::RENDER)
        })?;
        let hits = markup_hits(rendered.state());
        Ok((rendered.into_output(), hits))
    }

    /// Render and locate each distinct expression whose markup was escaped.
    pub(crate) fn render_warned(
        &self,
        template_name: &str,
        source: &str,
        context: &BTreeMap<String, Value>,
        locate: &dyn Fn(ComposeError) -> ComposeError,
    ) -> Result<(String, Vec<crate::Diagnostic>), ComposeError> {
        let (rendered, hits) = self
            .render_counted(template_name, source, context)
            .map_err(locate)?;
        let mut warnings = Vec::new();
        let mut places = std::collections::BTreeSet::new();
        for hit in 0..hits.min(MARKUP_PROBES) {
            let mut context = context.clone();
            context.insert(MARKUP_PROBE.to_owned(), hit.into());
            let probe = self.env.template_from_named_str(template_name, source);
            let error = match probe.and_then(|template| template.render(context)) {
                Err(error) if error.kind() == minijinja::ErrorKind::BadEscape => error,
                _ => break,
            };
            let Some(range) = error.range().filter(|range| places.insert(range.start)) else {
                continue;
            };
            let expression = source.get(range).unwrap_or_default().trim();
            let coded = codes::warn_render_escaped_markup(expression);
            let (code, message) = (coded.code(), coded.message().into_owned());
            let error = locate(coded_engine_error(
                error,
                code,
                message,
                template_name,
                source,
            ));
            for mut warning in crate::details::diagnostics(&error) {
                warning.severity = crate::DiagnosticSeverity::Warning;
                if error
                    .detail::<crate::RenderLocation>()
                    .is_some_and(|site| site.pass.is_some())
                    && let Some(site) = crate::render_error::render_site(&error)
                {
                    write!(warning.message, " (in {site})")
                        .expect("writing to a String cannot fail");
                }
                warnings.push(warning);
            }
        }
        Ok((rendered, warnings))
    }
}

fn template_render_error(error: minijinja::Error) -> ComposeError {
    let (code, message) = classify_render_error(&error);
    let name = error.name().unwrap_or("inline").to_owned();
    let source = error.template_source().unwrap_or_default().to_owned();
    coded_engine_error(error, code, message, &name, &source)
}

fn classify_render_error(error: &minijinja::Error) -> (sc_error::Code, String) {
    if error
        .source()
        .is_some_and(<dyn std::error::Error>::is::<RaisedException>)
    {
        (
            codes::ERR_RENDER_RAISED,
            error.detail().unwrap_or_default().to_owned(),
        )
    } else {
        let detail = error.detail().unwrap_or_default();
        (
            codes::ERR_RENDER_TEMPLATE,
            format!("{}: {detail}", error.kind()),
        )
    }
}

fn located_template_error(
    error: minijinja::Error,
    template_name: &str,
    source: &str,
) -> ComposeError {
    let (code, message) = classify_render_error(&error);
    coded_engine_error(error, code, message, template_name, source)
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Render a template string with the provided serializable context.
///
/// This is the stable one-shot convenience API over [`Renderer`].
///
/// # Errors
///
/// Returns [`ComposeError`] when template parsing or rendering fails.
pub fn render_template<T: serde::Serialize>(
    template: &str,
    context: T,
) -> Result<String, ComposeError> {
    Renderer::new().render(template, context)
}

/// Render pre-loaded template content without taking ownership of file
/// discovery or repository traversal.
///
/// # Errors
///
/// Returns [`ComposeError`] when template parsing or rendering fails.
pub fn render_loaded_template(
    request: LoadedTemplateRequest,
) -> Result<RenderedArtifact, ComposeError> {
    render_loaded_template_with_json_escape_mode(request, JsonEscapeMode::Auto)
}

/// Render pre-loaded template content with an explicit JSON interpolation
/// mode.
///
/// # Errors
///
/// Returns [`ComposeError`] when a supporting template cannot be compiled or
/// the requested template cannot be rendered.
pub fn render_loaded_template_with_json_escape_mode(
    request: LoadedTemplateRequest,
    json_escape_mode: JsonEscapeMode,
) -> Result<RenderedArtifact, ComposeError> {
    let mut env = Renderer::with_json_escape_mode(json_escape_mode).env;
    for asset in request.supporting_templates {
        env.add_template_owned(asset.template_name, asset.template_text)
            .map_err(template_render_error)?;
    }
    env.add_template_owned(request.template_name.clone(), request.template_text.clone())
        .map_err(template_render_error)?;
    let rendered = env
        .get_template(&request.template_name)
        .map_err(template_render_error)?
        .render(&request.context)
        .map_err(template_render_error)?;
    Ok(RenderedArtifact {
        rendered,
        template_name: request.template_name,
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::str;

    use quick_xml::Reader;
    use quick_xml::events::Event;
    use serde_json::json;

    use crate::OutputFormat;

    use super::{
        JsonEscapeMode, LoadedTemplateRequest, NamedTemplateAsset, Renderer, XML_REPLACEMENT_NCR,
        render_loaded_template, resolve_json_escape_mode, turtle_escape_filter,
    };

    #[test]
    fn markup_scan_handles_boundaries_and_long_non_markup_values() {
        for (text, expected) in [
            ("<a/", false),
            ("<a <b/>", true),
            ("<a> /", false),
            ("</a", false),
            ("</a <b>", true),
            ("&#x3c;", true),
            ("&;", false),
            ("&a b;", false),
            ("& &amp;", true),
        ] {
            assert_eq!(super::contains_markup(text), expected, "{text:?}");
        }
        for text in [
            "&".repeat(200_000),
            "<a".repeat(100_000),
            "</a".repeat(70_000),
        ] {
            assert!(!super::contains_markup(&text));
        }
    }

    #[test]
    fn markup_probe_caps_extra_renders_and_skips_them_without_hits() {
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };
        let calls = Arc::new(AtomicUsize::new(0));
        let observed = Arc::clone(&calls);
        let mut renderer = Renderer::new();
        renderer.env.add_function("tick", move || {
            observed.fetch_add(1, Ordering::SeqCst);
            "<br/>"
        });
        let observed = Arc::clone(&calls);
        renderer.env.add_function("plain", move || {
            observed.fetch_add(1, Ordering::SeqCst);
            "plain"
        });
        let context = std::collections::BTreeMap::new();
        let (_, warnings) = renderer
            .render_warned(
                "test.html.j2",
                "{% for n in range(25) %}{{ tick() }}{% endfor %}",
                &context,
                &|error| error,
            )
            .unwrap();
        assert_eq!(warnings.len(), 1);
        assert_eq!(calls.load(Ordering::SeqCst), 25 + (1..=20).sum::<usize>());
        calls.store(0, Ordering::SeqCst);
        let (_, warnings) = renderer
            .render_warned("test.html.j2", "{{ plain() }}", &context, &|error| error)
            .unwrap();
        assert!(warnings.is_empty());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn raised_exception_is_distinct_and_preserves_message() {
        let renderer = Renderer::new();
        let error = renderer
            .render_named(
                "example.j2",
                "first\n{{ raise_exception('stop now') }}",
                json!({}),
            )
            .unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_RENDER_RAISED);
        assert_eq!(error.message(), "stop now");
        let other = renderer
            .render("{{ 'not-a-number' | int }}", json!({}))
            .unwrap_err();
        assert_eq!(other.code(), crate::codes::ERR_RENDER_TEMPLATE);
        assert_eq!(
            renderer
                .render("hello {{ name }}\n", json!({"name": "Ada"}))
                .unwrap(),
            "hello Ada"
        );
    }

    #[test]
    fn loaded_template_raised_exception_has_the_same_code() {
        let request = LoadedTemplateRequest {
            template_name: "main.j2".into(),
            template_text: "first\n{{ raise_exception('loaded failure') }}".into(),
            context: std::collections::BTreeMap::default(),
            supporting_templates: vec![],
        };
        let error = render_loaded_template(request).unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_RENDER_RAISED);
        assert_eq!(error.message(), "loaded failure");
        let location = error.detail::<crate::RenderLocation>().unwrap();
        assert_eq!(location.template_name.as_deref(), Some("main.j2"));
        assert_eq!(location.line, Some(2));
    }

    #[test]
    fn refusing_undefined_names_the_printed_expression_and_default_stays_lenient() {
        let template =
            "{% if missing %}x{% endif %}{% for i in range(1, 3) %}{{ i }}{% endfor %}{{ title }}";
        assert_eq!(
            Renderer::new().render(template, json!({})).unwrap(),
            "12",
            "the default renderer keeps rendering undefined values as empty"
        );

        let error = Renderer::new()
            .refusing_undefined()
            .render(template, json!({}))
            .expect_err("printing an undefined value is refused");
        assert_eq!(error.code(), crate::codes::ERR_VAL_UNBOUND_VARIABLE);

        assert_eq!(
            Renderer::new()
                .refusing_undefined()
                .render(template, json!({ "title": "t" }))
                .unwrap(),
            "12t",
            "tests, loop locals and globals still work"
        );
    }

    #[test]
    fn renderer_can_render_multiple_templates_with_one_environment() {
        let renderer = Renderer::new();

        let first = renderer.render("hello {{ name }}", json!({ "name": "world" }));
        let second = renderer.render("bye {{ name }}", json!({ "name": "world" }));

        assert_eq!(first.unwrap(), "hello world");
        assert_eq!(second.unwrap(), "bye world");
    }

    #[test]
    fn renderer_supports_jinja_plus_modifier_opt_out() {
        let renderer = Renderer::new();

        let output = renderer
            .render(
                "before\n    {%+ if true %}\nvalue\n    {% endif %}\nafter\n",
                json!({}),
            )
            .unwrap();

        assert_eq!(output, "before\n    value\nafter");
    }

    #[test]
    fn renderer_keeps_auto_escape_scoped_to_html_like_names() {
        let renderer = Renderer::new();
        let context = json!({ "value": "<tag> &" });

        for template_name in [
            "payload.json5",
            "payload.js",
            "payload.yaml",
            "payload.yml",
            "payload.txt",
        ] {
            let output = renderer
                .render_named(template_name, "{{ value }}", context.clone())
                .unwrap();
            assert_eq!(output, "<tag> &", "unexpected escaping for {template_name}");
        }

        assert_eq!(
            renderer
                .render_named("payload.json", "{{ value }}", context.clone())
                .unwrap(),
            "\"<tag> &\""
        );

        for template_name in [
            "payload.html",
            "payload.htm",
            "payload.xml",
            "payload.html.j2",
        ] {
            let output = renderer
                .render_named(template_name, "{{ value }}", context.clone())
                .unwrap();
            assert_eq!(
                output, "&lt;tag&gt; &amp;",
                "missing escaping for {template_name}"
            );
        }

        let loaded = render_loaded_template(LoadedTemplateRequest {
            template_name: "payload.yml".to_owned(),
            template_text: "{{ value }}".to_owned(),
            context: context.as_object().unwrap().clone().into_iter().collect(),
            supporting_templates: Vec::new(),
        })
        .unwrap();
        assert_eq!(loaded.rendered, "<tag> &");
    }

    #[test]
    fn xml_char_safe_escapes_markup_then_all_xml_illegal_controls() {
        let renderer = Renderer::new();
        let mut input = "<".to_owned();
        for byte in 0_u8..=0x1f {
            input.push(byte as char);
        }
        input.push_str(">&\"'");

        let output = renderer
            .render("{{ value | xml_char_safe }}", json!({"value": input}))
            .unwrap();

        assert_eq!(output.matches(XML_REPLACEMENT_NCR).count(), 29);
        assert!(output.starts_with("&lt;"));
        assert!(output.contains(&format!(
            "{XML_REPLACEMENT_NCR}\t\n{XML_REPLACEMENT_NCR}{XML_REPLACEMENT_NCR}\r{XML_REPLACEMENT_NCR}"
        )));
        assert!(output.ends_with("&gt;&amp;&quot;&#x27;"));
    }

    #[test]
    fn xml_char_safe_preserves_ordinary_text() {
        let renderer = Renderer::new();
        let output = renderer
            .render(
                "{{ value | xml_char_safe }}",
                json!({"value": "ordinary text"}),
            )
            .unwrap();

        assert_eq!(output, "ordinary text");
    }

    #[test]
    fn xml_char_safe_protects_explicit_escape_and_xml_auto_escape() {
        let renderer = Renderer::new();
        let context = json!({"value": "<\0>"});

        let explicit = renderer
            .render_named(
                "report.xml.j2",
                "<root>{{ value | e }}</root>",
                context.clone(),
            )
            .unwrap();
        let implicit = renderer
            .render_named("report.xml.j2", "<root>{{ value }}</root>", context)
            .unwrap();

        assert_eq!(explicit, "<root>&lt;&#xfffd;&gt;</root>");
        assert_eq!(implicit, explicit);
    }

    #[test]
    fn xhtml_uses_the_xml_auto_escape_path() {
        let renderer = Renderer::new();
        let output = renderer
            .render_named(
                "report.xhtml.j2",
                "<root>{{ value }}</root>",
                json!({"value": "\0"}),
            )
            .unwrap();

        assert_eq!(output, "<root>&#xfffd;</root>");
    }

    #[test]
    fn renderer_preserves_slashes_in_markup_auto_escape() {
        let renderer = Renderer::new();
        let context = json!({ "value": "/tmp/path/to/report.xml" });

        for template_name in ["payload.html.j2", "payload.htm", "payload.xml"] {
            let output = renderer
                .render_named(template_name, "{{ value }}", context.clone())
                .unwrap();
            assert_eq!(output, "/tmp/path/to/report.xml", "changed {template_name}");
        }
    }

    #[test]
    fn renderer_json_auto_escape_round_trips_json_string_values() {
        let renderer = Renderer::new();
        let original = "quote \" slash \\\nline";
        let output = renderer
            .render_named("payload.json.j2", "{{ value }}", json!({"value": original}))
            .unwrap();

        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed, json!(original));
    }

    #[test]
    fn fuzz_001_renderer_json_escape_matches_checked_format_detection() {
        let renderer = Renderer::new();
        let original = "quote \" slash \\\nline";

        for template_name in ["payload.JSON.j2", "payload.json.J2", "payload.json.j2.j2"] {
            assert_eq!(
                OutputFormat::from_template_path(Path::new(template_name)),
                OutputFormat::Json,
                "checked-render format for {template_name}"
            );
            let output = renderer
                .render_named(template_name, "{{ value }}", json!({"value": original}))
                .unwrap();
            let parsed: serde_json::Value = serde_json::from_str(&output)
                .unwrap_or_else(|error| panic!("expected JSON for {template_name}: {error}"));
            assert_eq!(parsed, json!(original), "template={template_name}");
        }
    }

    #[test]
    fn json_escape_mode_resolution_uses_cli_then_frontmatter_then_auto() {
        const DEFAULT_MODE: JsonEscapeMode = resolve_json_escape_mode(None, None);
        assert_eq!(DEFAULT_MODE, JsonEscapeMode::Auto);
        assert_eq!(
            resolve_json_escape_mode(Some(JsonEscapeMode::Legacy), Some(JsonEscapeMode::Auto)),
            JsonEscapeMode::Legacy
        );
        assert_eq!(
            resolve_json_escape_mode(None, Some(JsonEscapeMode::Legacy)),
            JsonEscapeMode::Legacy
        );
        assert_eq!(resolve_json_escape_mode(None, None), JsonEscapeMode::Auto);
    }

    #[test]
    fn renderer_json_auto_escape_prevents_injected_top_level_keys() {
        let renderer = Renderer::new();
        let injected = r#"x", "injected": true, "y": "x"#;
        let output = renderer
            .render_named(
                "payload.json.j2",
                r#"{"sprint_id": {{ sprint_id }}}"#,
                json!({"sprint_id": injected}),
            )
            .unwrap();

        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["sprint_id"], json!(injected));
        assert!(parsed.get("injected").is_none());
    }

    #[test]
    fn renderer_json_legacy_mode_round_trips_manually_quoted_strings() {
        let renderer = Renderer::with_json_escape_mode(JsonEscapeMode::Legacy);
        let original = "quote \" slash \\\nline \u{0001} ☃";
        let output = renderer
            .render_named(
                "payload.json.j2",
                r#"{"value": "{{ value }}"}"#,
                json!({"value": original}),
            )
            .unwrap();

        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["value"], json!(original));
    }

    #[test]
    fn renderer_json_legacy_mode_cannot_inject_a_second_key() {
        let renderer = Renderer::with_json_escape_mode(JsonEscapeMode::Legacy);
        let injected = r#"x", "injected": true, "y": "x"#;
        let output = renderer
            .render_named(
                "payload.json.j2",
                r#"{"value": "{{ value }}"}"#,
                json!({"value": injected}),
            )
            .unwrap();

        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["value"], json!(injected));
        assert!(parsed.get("injected").is_none());
    }

    #[test]
    fn renderer_json_mode_does_not_change_markup_templates() {
        let renderer = Renderer::with_json_escape_mode(JsonEscapeMode::Legacy);
        let output = renderer
            .render_named(
                "payload.xml.j2",
                "<value>{{ value }}</value>",
                json!({"value": "<x>"}),
            )
            .unwrap();

        assert_eq!(output, "<value>&lt;x&gt;</value>");
    }

    // FUZZ-SHAPE-001 (adversarial fuzz campaign 20260817-1, shape-probe):
    // Legacy JSON mode serializes every interpolation through serde_json so a
    // `null` leaf keeps the canonical `null` token at every nesting depth.
    #[test]
    fn renderer_json_legacy_mode_null_representation_diverges_by_nesting_depth() {
        let renderer = Renderer::with_json_escape_mode(JsonEscapeMode::Legacy);
        let template = r#"{ "n": "{{ n }}" }"#;

        let top_level = renderer
            .render_named("payload.json.j2", template, json!({"n": null}))
            .unwrap();
        let nested_in_array = renderer
            .render_named("payload.json.j2", template, json!({"n": [null]}))
            .unwrap();
        let nested_in_object = renderer
            .render_named("payload.json.j2", template, json!({"n": {"x": null}}))
            .unwrap();

        assert_eq!(top_level, r#"{ "n": "null" }"#);
        assert_eq!(nested_in_array, r#"{ "n": "[null]" }"#);
        assert_eq!(nested_in_object, "{ \"n\": \"{\\\"x\\\":null}\" }");
    }

    // FUZZ-001 (adversarial fuzz campaign 20260811-3, shape-probe): JSON
    // auto-escape owns quoting for bare placeholders produced by
    // `template-init`; keeping the placeholder bare avoids double quoting.
    #[test]
    fn renderer_json_auto_escape_does_not_double_quote_a_pre_quoted_string_placeholder() {
        let renderer = Renderer::new();
        let output = renderer
            .render_named(
                "payload.json.j2",
                r#"{"worktree_path": {{ worktree_path }}}"#,
                json!({"worktree_path": "/tmp/wt"}),
            )
            .unwrap();

        let parsed: serde_json::Value = serde_json::from_str(&output)
            .unwrap_or_else(|error| panic!("expected valid JSON, got {output:?}: {error}"));
        assert_eq!(parsed["worktree_path"], json!("/tmp/wt"));
    }

    fn sprint_plan_body() -> &'static str {
        let source = include_str!("../../../.claude/skills/codex-orchestration/sprint-plan.md.j2");
        source
            .strip_prefix("---\n")
            .and_then(|source| source.split_once("\n---\n"))
            .map(|(_, body)| body)
            .expect("sprint-plan template must have declaration frontmatter")
    }

    fn sprint_plan_context(title: &str) -> serde_json::Value {
        json!({
            "id": "1.2",
            "title": title,
            "status": "planned",
            "branch": "main",
            "target": "develop",
        })
    }

    fn standalone_frontmatter_delimiter_count(rendered: &str) -> usize {
        rendered.lines().filter(|line| *line == "---").count()
    }

    #[test]
    fn frontmatter_safe_escapes_standalone_delimiters() {
        let renderer = Renderer::new();
        let output = renderer
            .render(
                "{{ value | frontmatter_safe }}",
                json!({"value": "before\n---\nafter"}),
            )
            .unwrap();

        assert_eq!(output, "before\n\\-\\-\\-\nafter");
    }

    #[test]
    fn frontmatter_safe_escapes_yaml_document_end_marker() {
        let renderer = Renderer::new();
        let output = renderer
            .render(
                "{{ value | frontmatter_safe }}",
                json!({"value": "before\n...\nafter"}),
            )
            .unwrap();

        assert_eq!(output, "before\n\\.\\.\\.\nafter");
    }

    #[test]
    fn frontmatter_safe_leaves_non_delimiter_text_byte_identical() {
        let renderer = Renderer::new();
        for value in ["ordinary text", "a---b", "a...b"] {
            let output = renderer
                .render("{{ value | frontmatter_safe }}", json!({"value": value}))
                .unwrap();
            assert_eq!(output, value);
        }
    }

    #[test]
    fn real_sprint_plan_template_round_trips_frontmatter_delimiters() {
        let title = "Injected frontmatter break\n---\nmalicious: true\n---";
        let rendered = Renderer::new()
            .render_named(
                "sprint-plan.md.j2",
                sprint_plan_body(),
                sprint_plan_context(title),
            )
            .unwrap();

        assert_eq!(standalone_frontmatter_delimiter_count(&rendered), 2);
        let frontmatter = crate::var_file::parse_input_value_contents(
            generated_sprint_plan_frontmatter(&rendered),
        )
        .unwrap();
        assert_eq!(frontmatter["title"], title);
        assert!(frontmatter.get("malicious").is_none());
    }

    #[test]
    fn real_sprint_plan_template_round_trips_worktree_delimiters() {
        let mut context = sprint_plan_context("ordinary title");
        let worktree = "injected worktree\n---\nmalicious: true\n---";
        context["worktree"] = json!(worktree);
        let rendered = Renderer::new()
            .render_named("sprint-plan.md.j2", sprint_plan_body(), context)
            .unwrap();

        assert_eq!(standalone_frontmatter_delimiter_count(&rendered), 2);
        let frontmatter = crate::var_file::parse_input_value_contents(
            generated_sprint_plan_frontmatter(&rendered),
        )
        .unwrap();
        assert_eq!(frontmatter["worktree"], worktree);
        assert!(frontmatter.get("malicious").is_none());
    }

    #[test]
    fn cdata_escape_round_trips_through_xml_parser() {
        let renderer = Renderer::new();
        let original = "before ]]> after";
        let output = renderer
            .render(
                "<root><![CDATA[{{ value | cdata_escape }}]]></root>",
                json!({"value": original}),
            )
            .unwrap();

        let mut reader = Reader::from_str(&output);
        reader.config_mut().trim_text(false);
        let mut content = String::new();
        loop {
            match reader.read_event().unwrap() {
                Event::CData(value) => content.push_str(str::from_utf8(value.as_ref()).unwrap()),
                Event::Eof => break,
                _ => {}
            }
        }
        assert_eq!(content, original);
    }

    #[test]
    fn cdata_escape_is_identity_without_cdata_terminator() {
        let renderer = Renderer::new();
        let output = renderer
            .render("{{ value | cdata_escape }}", json!({"value": "plain text"}))
            .unwrap();

        assert_eq!(output, "plain text");
    }

    #[test]
    fn real_plan_scope_template_round_trips_cdata_payload() {
        let source =
            include_str!("../../../.claude/skills/plan-hardening/01-plan-scope-review.xml.j2");
        let cdata_block = source
            .split("  <reviewer-findings-json>\n")
            .nth(1)
            .and_then(|tail| tail.split("  </reviewer-findings-json>").next())
            .expect("plan-hardening template must contain the reviewer CDATA block");
        let template =
            format!("<root><reviewer-findings-json>{cdata_block}</reviewer-findings-json></root>");
        let original = "finding before ]]> finding after";
        let rendered = Renderer::new()
            .render_named(
                "01-plan-scope-review.xml.j2",
                &template,
                json!({
                    "task_id": "FIX272-QA",
                    "phase": "fuzz-round-2",
                    "description": "CDATA regression",
                    "worktree_path": "/tmp/sc-compose",
                    "branch": "fix/272-format-aware-escaping",
                    "pr_target": "develop",
                    "source_of_truth": "docs/sprints/fix-272-format-aware-escaping.md",
                    "references": "crates/sc-composer/src/renderer.rs",
                    "round_id": "QA-272-002",
                    "round_index": 2,
                    "replay_nonce": "test-nonce",
                    "reviewer_findings_json": original,
                }),
            )
            .unwrap();

        let mut reader = Reader::from_str(&rendered);
        reader.config_mut().trim_text(false);
        let mut cdata_content = String::new();
        loop {
            match reader.read_event().unwrap() {
                Event::CData(value) => {
                    cdata_content.push_str(str::from_utf8(value.as_ref()).unwrap());
                }
                Event::Eof => break,
                _ => {}
            }
        }
        assert!(cdata_content.contains(original), "rendered XML: {rendered}");
    }

    #[test]
    fn turtle_escape_uses_turtle_string_literal_escapes() {
        let renderer = Renderer::new();
        let input = "\"\\\n\r\t";
        let expected = "\\\"\\\\\\n\\r\\t";
        assert_eq!(turtle_escape_filter(input), expected);
        let output = renderer
            .render("{{ value | turtle_escape }}", json!({"value": input}))
            .unwrap();

        assert_eq!(output, expected);
    }

    fn generated_sprint_plan_frontmatter(rendered: &str) -> &str {
        let start = rendered
            .find("---\nid:")
            .expect("rendered sprint plan must contain generated frontmatter")
            + 4;
        let body = &rendered[start..];
        let end = body
            .find("\n---\n")
            .expect("generated sprint plan frontmatter must close");
        &body[..end]
    }

    #[test]
    fn yaml_safe_quotes_colon_space_and_round_trips_yaml() {
        let renderer = Renderer::new();
        let original = "ADR-001: with colon";
        let output = renderer
            .render("{{ value | yaml_safe }}", json!({"value": original}))
            .unwrap();

        assert_eq!(output, r#""ADR-001: with colon""#);
        let parsed = crate::var_file::parse_input_value_contents(&output).unwrap();
        assert_eq!(parsed, original);
    }

    #[test]
    fn yaml_safe_escapes_backslash_before_quote() {
        let renderer = Renderer::new();
        let original = r#"backslash \ and "quote""#;
        let output = renderer
            .render("{{ value | yaml_safe }}", json!({"value": original}))
            .unwrap();

        assert_eq!(output, r#""backslash \\ and \"quote\"""#);
        let parsed = crate::var_file::parse_input_value_contents(&output).unwrap();
        assert_eq!(parsed, original);
    }

    #[test]
    fn yaml_safe_uses_literal_control_character_escapes() {
        let renderer = Renderer::new();
        let original = "line\nnext\tcolumn\r";
        let output = renderer
            .render("{{ value | yaml_safe }}", json!({"value": original}))
            .unwrap();

        assert_eq!(output, r#""line\nnext\tcolumn\r""#);
        assert!(!output[1..output.len() - 1].contains('\n'));
        let parsed = crate::var_file::parse_input_value_contents(&output).unwrap();
        assert_eq!(parsed, original);
    }

    #[test]
    fn yaml_safe_round_trips_ordinary_text_unchanged() {
        let renderer = Renderer::new();
        let original = "ordinary text with punctuation";
        let output = renderer
            .render("{{ value | yaml_safe }}", json!({"value": original}))
            .unwrap();

        let parsed = crate::var_file::parse_input_value_contents(&output).unwrap();
        assert_eq!(parsed, original);
    }

    #[test]
    fn yaml_safe_round_trips_delimiter_text_without_frontmatter_escape() {
        let renderer = Renderer::new();
        let original = "Release\n---\nNotes";
        let output = renderer
            .render("{{ value | yaml_safe }}", json!({"value": original}))
            .unwrap();

        let parsed = crate::var_file::parse_input_value_contents(&output).unwrap();
        assert_eq!(parsed, original);
    }

    #[test]
    fn real_sprint_plan_template_round_trips_yaml_frontmatter() {
        let title = "Release\n---\nNotes";
        let mut context = sprint_plan_context(title);
        context["worktree"] = json!("/tmp/sc-compose");
        let rendered = Renderer::new()
            .render_named("sprint-plan.md.j2", sprint_plan_body(), context)
            .unwrap();

        let frontmatter = crate::var_file::parse_input_value_contents(
            generated_sprint_plan_frontmatter(&rendered),
        )
        .unwrap();
        assert_eq!(frontmatter["title"], title);
        assert_eq!(frontmatter["worktree"], "/tmp/sc-compose");
    }

    #[test]
    fn md_table_safe_escapes_pipe_and_collapses_newline() {
        let renderer = Renderer::new();
        let output = renderer
            .render("{{ value | md_table_safe }}", json!({"value": "a|b\nc"}))
            .unwrap();

        assert_eq!(output, r"a\|b c");
    }

    #[test]
    fn md_table_safe_preserves_ordinary_text() {
        let renderer = Renderer::new();
        let output = renderer
            .render(
                "{{ value | md_table_safe }}",
                json!({"value": "ordinary text <&"}),
            )
            .unwrap();

        assert_eq!(output, "ordinary text <&");
    }

    #[test]
    fn md_table_safe_preserves_table_column_structure() {
        let renderer = Renderer::new();
        let output = renderer
            .render("| {{ v | md_table_safe }} |", json!({"v": "cache|hit"}))
            .unwrap();
        let unescaped_pipes = output
            .chars()
            .enumerate()
            .filter(|(index, character)| {
                *character == '|' && (*index == 0 || output.as_bytes()[*index - 1] != b'\\')
            })
            .count();

        assert_eq!(unescaped_pipes, 2);
        assert_eq!(output, r"| cache\|hit |");
    }

    #[test]
    fn renderer_supports_issue_270_dict_get_with_default() {
        let renderer = Renderer::new();
        let output = renderer
            .render(r#"{{ row.get("k", "n/a") }}"#, json!({"row": {"k": "v"}}))
            .unwrap();

        assert_eq!(output, "v");
    }

    #[test]
    fn renderer_supports_dict_get_without_default_for_present_key() {
        let renderer = Renderer::new();
        let output = renderer
            .render(r#"{{ row.get("k") }}"#, json!({"row": {"k": "v"}}))
            .unwrap();

        assert_eq!(output, "v");
    }

    #[test]
    fn renderer_returns_empty_for_missing_dict_get_without_default() {
        let renderer = Renderer::new();
        let output = renderer
            .render(r#"{{ row.get("missing") }}"#, json!({"row": {"k": "v"}}))
            .unwrap();

        assert_eq!(output, "");
    }

    #[test]
    fn renderer_returns_default_for_missing_dict_get() {
        let renderer = Renderer::new();
        let output = renderer
            .render(
                r#"{{ row.get("missing", "n/a") }}"#,
                json!({"row": {"k": "v"}}),
            )
            .unwrap();

        assert_eq!(output, "n/a");
    }

    #[test]
    fn renderer_rejects_get_on_non_map_value() {
        let renderer = Renderer::new();
        let error = renderer
            .render(r#"{{ row.get("k", "n/a") }}"#, json!({"row": "text"}))
            .unwrap_err();

        assert_eq!(error.code(), crate::codes::ERR_RENDER_TEMPLATE);
    }

    #[test]
    fn renderer_rejects_unrecognized_map_method() {
        let renderer = Renderer::new();
        let error = renderer
            .render("{{ row.items() }}", json!({"row": {"k": "v"}}))
            .unwrap_err();

        assert_eq!(error.code(), crate::codes::ERR_RENDER_TEMPLATE);
    }

    #[test]
    fn renderer_rejects_out_of_range_dict_get_arities() {
        let renderer = Renderer::new();

        for template in ["{{ row.get() }}", r#"{{ row.get("k", "v", "extra") }}"#] {
            let error = renderer
                .render(template, json!({"row": {"k": "v"}}))
                .unwrap_err();

            assert_eq!(error.code(), crate::codes::ERR_RENDER_TEMPLATE);
        }
    }

    #[test]
    fn renderer_renders_atm_core_smoke_report_deviation_row() {
        let renderer = Renderer::new();
        let template = r#"{% set deviations = report.rows | selectattr("verdict", "ne", "PASS") | list -%}{% for row in deviations -%}{{ row.get("observed_behavior", "n/a") }}|{{ row.get("expected_behavior", "n/a") }}|{{ row.get("likely_root_cause", "n/a") }}|{{ row.get("artifact_pointer", "n/a") }}{% endfor -%}"#;
        let output = renderer
            .render(
                template,
                json!({
                    "report": {
                        "rows": [{
                            "id": "FIX270-NONPASS",
                            "verdict": "FAIL",
                            "observed_behavior": "rendered a deviation report"
                        }]
                    }
                }),
            )
            .unwrap();

        assert_eq!(output, "rendered a deviation report|n/a|n/a|n/a");
    }

    #[test]
    fn render_loaded_template_rejects_malformed_supporting_templates() {
        let error = render_loaded_template(LoadedTemplateRequest {
            template_name: "report.html.j2".to_owned(),
            template_text: "{{ value }}".to_owned(),
            context: json!({ "value": "ok" })
                .as_object()
                .unwrap()
                .clone()
                .into_iter()
                .collect(),
            supporting_templates: vec![NamedTemplateAsset {
                template_name: "shared/base.html.j2".to_owned(),
                template_text: "{% if broken %}".to_owned(),
            }],
        })
        .unwrap_err();

        assert_eq!(error.code(), crate::codes::ERR_RENDER_TEMPLATE);
    }

    #[test]
    fn bad_delimiters_are_an_argument_error_whose_source_is_the_engine_error() {
        let mode = || super::TemplateEscapeMode::Json(super::JsonEscapeMode::Auto);
        for (open, close, engine) in [
            ("", "", "invalid custom delimiters"),
            ("", "}}", "invalid custom delimiters"),
            ("{%", "%}", "invalid custom delimiters"),
            (
                "{{",
                "",
                "syntax error: unexpected end of variable block (in <string>:1)",
            ),
            (
                " ",
                " ",
                "syntax error: unexpected end of input, expected end of variable block (in <string>:1)",
            ),
            (
                "{{",
                " }}",
                "syntax error: unexpected `}`, expected end of variable block (in <string>:1)",
            ),
            (
                "{{",
                "\t}}",
                "syntax error: unexpected `}`, expected end of variable block (in <string>:1)",
            ),
        ] {
            let Err(error) = Renderer::with_delimiters(open, close, mode()) else {
                panic!("{open:?} {close:?} is rejected");
            };
            assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
            assert_eq!(
                error.message(),
                format!(
                    "argument `delimiters` must be valid delimiter tokens; got {open:?}, {close:?}"
                )
            );
            let cause = std::error::Error::source(&error).expect("the engine error is the source");
            assert_eq!(cause.to_string(), engine, "{open:?} {close:?}");
        }
    }
    #[test]
    fn word_like_delimiter_pairs_the_engine_renders_are_accepted() {
        let mode = || super::TemplateEscapeMode::Json(super::JsonEscapeMode::Auto);
        for (open, close, template) in [
            ("[[", "end]]", "[[ name end]]"),
            ("a", "b", "a name b"),
            ("{%x", "x%}", "{%x name x%}"),
            ("[[", "x", "[[ name x"),
            ("x", "x", "x name x"),
        ] {
            let engine = Renderer::with_delimiters(open, close, mode())
                .unwrap_or_else(|error| panic!("{open:?} {close:?}: {error}"));
            let rendered = engine
                .render(template, serde_json::json!({ "name": "Ada" }))
                .unwrap();
            assert_eq!(rendered, "Ada", "{open:?} {close:?}");
        }
    }
    #[test]
    fn a_pair_that_contains_every_letter_skips_the_probe_and_builds() {
        let mode = super::TemplateEscapeMode::Json(super::JsonEscapeMode::Auto);
        Renderer::with_delimiters("abcdefghijklm", "nopqrstuvwxyz", mode).unwrap();
    }
}
