//! Typed details and projections for shared errors.
use std::path::PathBuf;

use crate::{Diagnostic, DiagnosticSeverity, RecoveryHint, include::SourceLocation};
use sc_error::Error;

/// The location text printed once after a render error: `file:line`, root-relative once located.
#[derive(Clone, Debug)]
pub(crate) struct ShownLocation(pub(crate) String);

/// The `file:line` text of a render error's location, shown once after its message.
#[must_use]
pub fn shown_location(error: &sc_error::Error) -> Option<String> {
    error.detail::<ShownLocation>().map(|shown| shown.0.clone())
}

/// Include chain attached to a failure.
#[derive(Clone, Debug)]
pub struct IncludeChain(pub Vec<PathBuf>);
/// Recovery hints attached to a failure.
#[derive(Clone, Debug)]
pub struct RecoveryHints(pub Vec<RecoveryHint>);
/// Location and source context attached to a render failure.
#[derive(Clone, Debug)]
pub struct RenderLocation {
    /// Name of the template.
    pub template_name: Option<String>,
    /// One-based line number.
    pub line: Option<usize>,
    /// One-based column number.
    pub column: Option<usize>,
    /// Source line text.
    pub line_text: Option<String>,
    /// Source file and include chain.
    pub source: Option<SourceLocation>,
    /// Path of the pass input.
    pub pass_input_path: Option<PathBuf>,
}
/// Validation diagnostics attached to a failure.
#[derive(Clone, Debug)]
pub struct ValidationDiagnostics(pub Vec<Diagnostic>);
/// Paths attempted during resolution.
#[derive(Clone, Debug)]
pub struct AttemptedPaths(pub Vec<PathBuf>);

/// Return the recorded line, if available.
#[must_use]
pub fn error_location(error: &Error) -> Option<usize> {
    let location = error.detail::<RenderLocation>()?;
    location
        .source
        .as_ref()
        .map(|source| source.line)
        .or(location.line)
}
/// Return the recorded column, if available.
#[must_use]
pub fn error_column(error: &Error) -> Option<usize> {
    let location = error.detail::<RenderLocation>()?;
    location.source.as_ref().and(location.column)
}
/// Return the recorded include chain.
#[must_use]
pub fn include_chain(error: &Error) -> &[PathBuf] {
    error.detail::<IncludeChain>().map_or(&[], |chain| &chain.0)
}
/// Return the recorded recovery hints.
#[must_use]
pub fn recovery_hints(error: &Error) -> &[RecoveryHint] {
    error
        .detail::<RecoveryHints>()
        .map_or(&[], |hints| &hints.0)
}
/// Return the attached recovery hints, then the catalog hint when it adds text.
#[must_use]
pub fn hints(error: &Error) -> Vec<RecoveryHint> {
    let mut hints = recovery_hints(error).to_vec();
    let catalog = error.hint();
    if !catalog.is_empty() && !hints.iter().any(|hint| hint.to_string() == catalog) {
        hints.push(RecoveryHint::new(crate::RecoveryHintKind::Text {
            text: catalog,
        }));
    }
    hints
}
/// Project a shared error to the existing diagnostic representation.
#[must_use]
pub fn diagnostics(error: &Error) -> Vec<Diagnostic> {
    if let Some(diagnostics) = error.detail::<ValidationDiagnostics>()
        && !diagnostics.0.is_empty()
    {
        return diagnostics.0.clone();
    }
    let code = error.code().unwrap_or(crate::codes::ERR_RENDER_WRITE);
    let mut message = error.message().to_owned();
    if error.class() == crate::codes::CONFIG {
        crate::error::append_source_chain(&mut message, error);
    }
    let mut diagnostic = Diagnostic::new(DiagnosticSeverity::Error, code, message)
        .with_include_chain(include_chain(error).to_vec());
    let hints: Vec<String> = hints(error).iter().map(ToString::to_string).collect();
    diagnostic.hints = (!hints.is_empty()).then_some(hints);
    if let Some(location) = error.detail::<RenderLocation>() {
        if let Some(source) = &location.source {
            diagnostic = diagnostic
                .with_path(source.path.clone())
                .with_include_chain(source.include_chain.clone());
            diagnostic.line = Some(source.line);
            diagnostic.column = location.column;
        } else if let Some(path) = &location.pass_input_path {
            diagnostic = diagnostic.with_path(path.clone());
        }
    }
    vec![diagnostic]
}

pub(crate) trait ErrorExt {
    fn with_recovery_hint(self, hint: RecoveryHint) -> Self;
    fn with_include_chain(self, chain: Vec<PathBuf>) -> Self;
}
impl ErrorExt for Error {
    fn with_recovery_hint(self, hint: RecoveryHint) -> Self {
        let mut hints = recovery_hints(&self).to_vec();
        hints.push(hint);
        self.with_detail(RecoveryHints(hints))
    }
    fn with_include_chain(self, chain: Vec<PathBuf>) -> Self {
        self.with_detail(IncludeChain(chain))
    }
}

pub(crate) fn include_error(error: Error, chain: &[PathBuf]) -> Error {
    error.with_include_chain(chain.to_vec())
}

pub(crate) mod code_serde {
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _};
    use std::borrow::Borrow;
    pub fn serialize<S: Serializer>(
        code: impl Borrow<sc_error::Code>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(code.borrow().wire())
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<sc_error::Code, D::Error> {
        let wire = String::deserialize(deserializer)?;
        crate::codes::ALL
            .iter()
            .copied()
            .find(|code| code.wire() == wire)
            .ok_or_else(|| D::Error::custom(format!("unknown error code: {wire}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RecoveryHintKind, codes};

    #[test]
    fn details_coexist_and_project_located_error() {
        let hint = RecoveryHint::new(RecoveryHintKind::InspectInput {
            description: "input".into(),
        });
        let source = SourceLocation {
            path: "child.j2".into(),
            line: 7,
            include_chain: vec!["root.j2".into(), "child.j2".into()],
        };
        let error = codes::err_render_template("bad")
            .with_recovery_hint(hint.clone())
            .with_include_chain(vec!["root.j2".into()])
            .with_detail(RenderLocation {
                template_name: Some("child".into()),
                line: Some(7),
                column: Some(3),
                line_text: None,
                source: Some(source.clone()),
                pass_input_path: None,
            });
        assert_eq!(error_location(&error), Some(7));
        assert_eq!(error_column(&error), Some(3));
        assert_eq!(recovery_hints(&error), &[hint]);
        assert_eq!(include_chain(&error), &[PathBuf::from("root.j2")]);
        let diagnostic = &diagnostics(&error)[0];
        assert_eq!(diagnostic.code, codes::ERR_RENDER_TEMPLATE);
        assert_eq!(diagnostic.message, "bad");
        assert_eq!(diagnostic.path.as_deref(), Some(source.path.as_path()));
        assert_eq!((diagnostic.line, diagnostic.column), (Some(7), Some(3)));
        assert_eq!(diagnostic.include_chain, source.include_chain);
    }

    #[test]
    fn location_prefers_source_and_column_requires_source() {
        let location = RenderLocation {
            template_name: None,
            line: Some(12),
            column: Some(3),
            line_text: None,
            source: Some(SourceLocation {
                path: "child.j2".into(),
                line: 7,
                include_chain: vec![],
            }),
            pass_input_path: None,
        };
        let located = codes::err_render_template("bad").with_detail(location.clone());
        assert_eq!(error_location(&located), Some(7));
        assert_eq!(error_column(&located), Some(3));
        let unlocated = codes::err_render_template("bad").with_detail(RenderLocation {
            source: None,
            ..location
        });
        assert_eq!(error_location(&unlocated), Some(12));
        assert_eq!(error_column(&unlocated), None);
    }

    #[test]
    fn collected_diagnostics_and_config_causes_are_preserved() {
        let collected = Diagnostic::new(DiagnosticSeverity::Warning, codes::ERR_VAL_EMPTY, "first");
        let error =
            codes::err_val_empty().with_detail(ValidationDiagnostics(vec![collected.clone()]));
        assert_eq!(diagnostics(&error), vec![collected]);
        let config = codes::err_config_read("config").with_source(std::io::Error::other("cause"));
        assert_eq!(diagnostics(&config)[0].message, "config: cause");
        let uncoded = Error::uncoded(codes::RENDER, "uncoded");
        assert_eq!(diagnostics(&uncoded)[0].code, codes::ERR_RENDER_WRITE);
    }

    #[test]
    fn code_serde_roundtrips_known_wires_and_rejects_unknown() {
        #[derive(Debug, serde::Serialize, serde::Deserialize)]
        struct Record {
            #[serde(with = "super::code_serde")]
            code: sc_error::Code,
        }
        let encoded = serde_json::to_string(&Record {
            code: codes::ERR_CONFIG_READ,
        })
        .unwrap();
        assert_eq!(encoded, r#"{"code":"ERR_CONFIG_READ"}"#);
        assert_eq!(
            serde_json::from_str::<Record>(&encoded).unwrap().code,
            codes::ERR_CONFIG_READ
        );
        serde_json::from_str::<Record>(r#"{"code":"WARN_CONFIG_FILE_UNREADABLE"}"#).unwrap_err();
        serde_json::from_str::<Record>(r#"{"code":"UNKNOWN"}"#).unwrap_err();
    }
}
