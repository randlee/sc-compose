use std::fmt;

use anyhow::{Error, anyhow};
use sc_composer::{
    ComposeError, Diagnostic, DiagnosticSeverity, RecoveryHint, RecoveryHintKind, WriteError,
};
use sc_error::Code;

#[derive(Debug)]
pub(crate) struct CommandError {
    pub(crate) exit_code: i32,
    pub(crate) code: Option<Code>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) recovery_hints: Vec<RecoveryHint>,
    pub(crate) error: Error,
    pub(crate) show_allowed_roots: bool,
    /// The failure is a write to stdout, so the JSON error document cannot be written there either.
    pub(crate) stdout_failed: bool,
}

impl CommandError {
    pub(crate) fn usage(error: Error) -> Self {
        Self {
            exit_code: crate::exit_codes::USAGE_FAIL,
            code: None,
            diagnostics: Vec::new(),
            recovery_hints: Vec::new(),
            error,
            show_allowed_roots: true,
            stdout_failed: false,
        }
    }

    /// A failure with a stable code; the exit status comes from the code's class.
    pub(crate) fn coded(error: Error, code: Code) -> Self {
        Self::coded_with_hints(error, code, Vec::new())
    }

    pub(crate) fn coded_with_hints(
        error: Error,
        diagnostic_code: Code,
        recovery_hints: Vec<RecoveryHint>,
    ) -> Self {
        Self {
            exit_code: exit_for(diagnostic_code.class()),
            code: Some(diagnostic_code),
            diagnostics: vec![Diagnostic::new(
                DiagnosticSeverity::Error,
                diagnostic_code,
                format!("{error:#}"),
            )],
            recovery_hints: recovery_hints
                .into_iter()
                .chain(catalog_hint(diagnostic_code))
                .collect(),
            error,
            show_allowed_roots: true,
            stdout_failed: false,
        }
    }

    pub(crate) fn compose(error: ComposeError) -> Self {
        let checked = error.detail::<sc_composer::OutputCheckError>().is_some();
        Self {
            exit_code: exit_for(error.class()),
            code: error.code(),
            diagnostics: sc_composer::diagnostics(&error),
            recovery_hints: if checked {
                Vec::new()
            } else {
                sc_composer::hints(&error)
            },
            error: anyhow!(error),
            show_allowed_roots: true,
            stdout_failed: false,
        }
    }

    pub(crate) fn without_allowed_roots(mut self) -> Self {
        self.show_allowed_roots = false;
        self
    }

    pub(crate) fn render_write(error: Error) -> Self {
        Self::coded(error, sc_composer::codes::ERR_RENDER_WRITE)
    }

    pub(crate) fn stdout_write(error: Error) -> Self {
        Self {
            stdout_failed: true,
            ..Self::render_write(error)
        }
    }

    pub(crate) fn write_output(error: WriteError) -> Self {
        let mut diagnostic = error.diagnostic().clone();
        let error = sc_error::Error::from(error);
        let recovery_hints = sc_composer::hints(&error);
        let error = anyhow!(error);
        diagnostic.message = format!("{error:#}");
        Self {
            exit_code: exit_for(diagnostic.code.class()),
            code: Some(diagnostic.code),
            diagnostics: vec![diagnostic],
            recovery_hints,
            error,
            show_allowed_roots: true,
            stdout_failed: false,
        }
    }
}

impl From<sc_error::Error> for CommandError {
    fn from(error: sc_error::Error) -> Self {
        Self::compose(error)
    }
}

impl CommandError {
    /// The render site of a located render error, and the causes worth showing: the engine
    /// error in the chain is dropped exactly when a site replaces its text and location.
    pub(crate) fn site_and_causes(&self) -> (Option<String>, Vec<String>) {
        let site = self
            .error
            .downcast_ref::<ComposeError>()
            .and_then(sc_composer::render_site);
        let causes = self
            .error
            .chain()
            .skip(1)
            .filter(|link| site.is_none() || !sc_composer::is_render_engine_cause(*link))
            .map(ToString::to_string)
            .collect();
        (site, causes)
    }

    /// The message, its causes, then a render location once.
    fn chain_text(&self) -> String {
        let (site, causes) = self.site_and_causes();
        let mut text = self.error.to_string();
        for cause in causes {
            text.push_str(": ");
            text.push_str(&cause);
        }
        if let Some(site) = site {
            text.extend([" (in ", site.as_str(), ")"]);
        }
        text
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self
            .error
            .downcast_ref::<ComposeError>()
            .is_some_and(|error| {
                error.class() == sc_composer::codes::VALIDATION && !self.diagnostics.is_empty()
            })
        {
            for (index, diagnostic) in self.diagnostics.iter().enumerate() {
                if index > 0 {
                    writeln!(f)?;
                }
                write!(
                    f,
                    "{}",
                    crate::commands::compose::format_diagnostic(diagnostic)
                )?;
            }
        } else if let Some(code) = self.code {
            write!(f, "{}: {}", code.wire(), self.chain_text())?;
        } else {
            write!(f, "{:#}", self.error)?;
        }
        if let Some(chain) = located_render_include_chain(&self.error) {
            write!(f, " | include_chain={chain}")?;
        }
        for hint in &self.recovery_hints {
            write!(f, "\nrecovery: {}", format_recovery_hint(hint))?;
        }
        Ok(())
    }
}

impl std::error::Error for CommandError {}

fn format_recovery_hint(hint: &RecoveryHint) -> String {
    match &hint.kind {
        RecoveryHintKind::InspectPath { path } => format!(
            "inspect {}",
            sc_composer_beads::error::escape_human_text(&path.display().to_string())
        ),
        _ => hint.to_string(),
    }
}

/// Return the include chain of a render error raised inside an included file,
/// formatted like validation diagnostics, so text output names it too.
fn located_render_include_chain(error: &Error) -> Option<String> {
    let error = error.downcast_ref::<ComposeError>()?;
    if error.class() != sc_composer::codes::RENDER {
        return None;
    }
    let chain = &error
        .detail::<sc_composer::RenderLocation>()?
        .source
        .as_ref()?
        .include_chain;
    (chain.len() > 1).then(|| sc_composer::include_chain_text(chain))
}

#[cfg(test)]
mod write_error_tests {
    #[test]
    fn append_precondition_error_preserves_json_path_and_escapes_recovery_text() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("records\u{202e}.jsonl");
        std::fs::write(&path, "{}").unwrap();
        let composed = sc_composer::ComposeResult {
            rendered_text: "{}".to_owned(),
            resolve_result: sc_composer::ResolveResult {
                resolved_path: "record.json.j2".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let native = sc_composer::write_composed(
            &composed,
            Some(&path),
            sc_composer::WriteOptions {
                dry_run: false,
                append: true,
            },
        )
        .unwrap_err();
        let error = super::CommandError::write_output(native);
        let envelope: serde_json::Value = serde_json::from_str(
            &serde_json::to_string_pretty(&sc_composer::DiagnosticEnvelope::new(
                serde_json::json!({}),
                error.diagnostics.clone(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            envelope["diagnostics"][0]["code"],
            "ERR_RENDER_APPEND_NO_FINAL_NEWLINE"
        );
        assert_eq!(envelope["diagnostics"][0]["path"], serde_json::json!(path));
        let human = error.to_string();
        assert!(!human.contains('\u{202e}'), "{human:?}");
        assert!(
            !human
                .chars()
                .any(|character| character.is_control() && character != '\n')
        );
        let hint = human
            .lines()
            .find(|line| line.starts_with("recovery: inspect "))
            .unwrap();
        assert!(hint.ends_with("records\\u{202E}.jsonl"), "{hint}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
    }
}

pub(crate) fn exit_for(class: sc_error::Class) -> i32 {
    crate::exit_codes::CLASS_EXIT
        .iter()
        .find_map(|(known, exit)| (*known == class).then_some(*exit))
        .unwrap_or(crate::exit_codes::VALIDATION_OR_RENDER_FAIL)
}

#[cfg(test)]
mod exit_class_tests {
    use super::exit_for;
    #[derive(Debug)]
    enum V190Class {
        Resolve,
        Include,
        Validation,
        Render,
        Config,
        Extract,
        Notice,
    }
    use V190Class::*;
    const V190: &[(&str, V190Class, i32, Option<&str>)] =
        include!("../../sc-composer/tests/data/error_class_v190.in");

    #[test]
    fn every_code_keeps_its_v190_exit_status() {
        let codes: Vec<_> = sc_composer::codes::ALL
            .iter()
            .chain(sc_compose_config::codes::ALL)
            .collect();
        assert_eq!(codes.len(), 97);
        assert_eq!(V190.len(), 97);
        for (wire, _, exit, _) in V190 {
            let code = codes
                .iter()
                .find(|code| code.wire() == *wire)
                .unwrap_or_else(|| panic!("missing {wire}"));
            assert_eq!(exit_for(code.class()), *exit, "{wire}");
        }
    }
    #[test]
    fn beads_codes_keep_the_v190_exit_rule() {
        for code in sc_composer_beads::codes::ALL {
            let expected = if code.class() == sc_composer_beads::codes::REQUEST {
                3
            } else {
                2
            };
            assert_eq!(exit_for(code.class()), expected, "{}", code.wire());
        }
    }
    #[test]
    fn wires_are_unique_across_crates() {
        assert!(
            sc_error::duplicate_wires(&[
                sc_composer::codes::ALL,
                sc_compose_config::codes::ALL,
                sc_composer_beads::codes::ALL
            ])
            .is_empty()
        );
    }
    #[test]
    fn uncovered_classes_have_an_exit() {
        let classes: Vec<_> = sc_composer::codes::CLASSES
            .iter()
            .chain(sc_composer_beads::codes::CLASSES)
            .chain(sc_compose_config::codes::CLASSES)
            .copied()
            .collect();
        assert!(sc_error::uncovered_classes(crate::exit_codes::CLASS_EXIT, &classes).is_empty());
    }
    #[test]
    fn exit_for_unknown_class_falls_back_to_validation() {
        static OTHER: sc_error::ClassRow = sc_error::ClassRow { name: "OTHER" };
        assert_eq!(
            exit_for(sc_error::Class::new(&OTHER)),
            crate::exit_codes::VALIDATION_OR_RENDER_FAIL
        );
    }
}

/// The code's own catalog hint, when it has one.
fn catalog_hint(code: Code) -> Option<RecoveryHint> {
    let text = code.hint();
    (!text.is_empty()).then(|| {
        RecoveryHint::new(RecoveryHintKind::Text {
            text: text.to_owned(),
        })
    })
}
