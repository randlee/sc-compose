//! Compose and validation preparation must emit identical ordered evidence.
use std::collections::BTreeMap;

use sc_composer::observer::{
    CompositionObserver, IncludeOutcomeEvent, ObservationEvent, ResolveAttemptEvent,
    ResolveOutcomeEvent,
};
use sc_composer::{ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot};

#[derive(Default)]
struct Trace(Vec<ObservationEvent>);

impl CompositionObserver for Trace {
    fn on_resolve_attempt(&mut self, event: &ResolveAttemptEvent) {
        self.0.push(ObservationEvent::ResolveAttempt(event.clone()));
    }
    fn on_resolve_outcome(&mut self, event: &ResolveOutcomeEvent) {
        self.0.push(ObservationEvent::ResolveOutcome(event.clone()));
    }
    fn on_include_outcome(&mut self, event: &IncludeOutcomeEvent) {
        self.0
            .push(ObservationEvent::IncludeExpandOutcome(event.clone()));
    }
}

fn assert_preparation_parity(
    source: Option<&str>,
    expected_code: Option<sc_composer::DiagnosticCode>,
) {
    let directory = tempfile::tempdir().unwrap();
    if let Some(source) = source {
        std::fs::write(directory.path().join("template.j2"), source).unwrap();
    }
    let request = ComposeRequest {
        runtime: None,
        mode: ComposeMode::File {
            template_path: "template.j2".into(),
        },
        root: ConfiningRoot::new(directory.path()).unwrap(),
        vars_input: BTreeMap::new(),
        vars_env: BTreeMap::new(),
        vars_defaults: BTreeMap::new(),
        guidance_block: None,
        user_prompt: None,
        policy: ComposePolicy::default(),
    };
    let mut compose_trace = Trace::default();
    let mut validate_trace = Trace::default();
    let compose = sc_composer::compose_with_observer(&request, &mut compose_trace);
    let validate = sc_composer::validate_with_observer(&request, &mut validate_trace);
    assert_eq!(
        compose
            .as_ref()
            .err()
            .and_then(sc_composer::ComposeError::code),
        expected_code
    );
    assert_eq!(
        validate
            .as_ref()
            .err()
            .and_then(sc_composer::ComposeError::code),
        expected_code
    );
    assert_eq!(compose_trace.0, validate_trace.0);
    assert!(
        matches!(&compose_trace.0[0], ObservationEvent::ResolveAttempt(event) if event.template == "template.j2")
    );
    assert!(matches!(
        &compose_trace.0[1],
        ObservationEvent::ResolveOutcome(_)
    ));
    if source.is_some() {
        assert_eq!(compose_trace.0.len(), 3);
        assert!(matches!(
            &compose_trace.0[2],
            ObservationEvent::IncludeExpandOutcome(_)
        ));
    } else {
        assert_eq!(compose_trace.0.len(), 2);
    }
}

#[test]
fn compose_and_validate_preparation_success_events_match() {
    assert_preparation_parity(Some("hello"), None);
}

#[test]
fn compose_and_validate_resolution_failure_events_match() {
    assert_preparation_parity(None, Some(sc_composer::DiagnosticCode::ErrResolveNotFound));
}

#[test]
fn compose_and_validate_include_failure_events_match() {
    assert_preparation_parity(
        Some("@<missing.j2>"),
        Some(sc_composer::DiagnosticCode::ErrIncludeNotFound),
    );
}
