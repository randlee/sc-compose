//! Observer traits and event types for composition telemetry hooks.

use std::path::PathBuf;

use serde::Serialize;

use crate::Diagnostic;

fn serialize_optional_code<S: serde::Serializer>(
    code: impl std::borrow::Borrow<Option<sc_error::Code>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    code.borrow()
        .as_ref()
        .map(|code| code.wire())
        .serialize(serializer)
}

/// Structured event emitted through an [`ObservationSink`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum ObservationEvent {
    /// Pass start notification.
    PassStart(PassStartEvent),
    /// Pass end notification.
    PassEnd(PassEndEvent),
    /// Verify start notification.
    VerifyStart(VerifyStartEvent),
    /// Verify end notification.
    VerifyEnd(VerifyEndEvent),
    /// Resolver attempt notification.
    ResolveAttempt(ResolveAttemptEvent),
    /// Resolver outcome notification.
    ResolveOutcome(ResolveOutcomeEvent),
    /// Include expansion outcome notification.
    IncludeExpandOutcome(IncludeOutcomeEvent),
    /// Validation outcome notification.
    ValidationOutcome(ValidationOutcomeEvent),
    /// Render outcome notification.
    RenderOutcome(RenderOutcomeEvent),
}

/// Sink trait for consumers that want a single event-stream interface.
pub trait ObservationSink {
    /// Emit one structured observation event from the composition observer API.
    ///
    /// This trait method is unrelated to any deprecated logger-specific
    /// compatibility helpers such as `Logger::emit()` in downstream hosts.
    fn emit(&mut self, event: &ObservationEvent);
}

/// Open observer trait used by embedded hosts and the CLI.
pub trait CompositionObserver {
    /// Called when a pass starts.
    fn on_pass_start(&mut self, _event: &PassStartEvent) {}

    /// Called when a pass ends.
    fn on_pass_end(&mut self, _event: &PassEndEvent) {}

    /// Called when verify starts.
    fn on_verify_start(&mut self, _event: &VerifyStartEvent) {}

    /// Called when verify ends.
    fn on_verify_end(&mut self, _event: &VerifyEndEvent) {}

    /// Called when resolution starts.
    fn on_resolve_attempt(&mut self, _event: &ResolveAttemptEvent) {}

    /// Called when resolution completes or fails.
    fn on_resolve_outcome(&mut self, _event: &ResolveOutcomeEvent) {}

    /// Called when include expansion completes or fails.
    fn on_include_outcome(&mut self, _event: &IncludeOutcomeEvent) {}

    /// Called when validation completes.
    fn on_validation_outcome(&mut self, _event: &ValidationOutcomeEvent) {}

    /// Called when rendering completes or fails.
    fn on_render_outcome(&mut self, _event: &RenderOutcomeEvent) {}
}

/// Default no-op observer used when no host implementation is injected.
#[derive(Debug, Default)]
pub struct NoopObserver;

impl CompositionObserver for NoopObserver {}

impl ObservationSink for NoopObserver {
    fn emit(&mut self, _event: &ObservationEvent) {}
}

/// Event emitted when a render pass starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PassStartEvent {
    /// The pass number about to render.
    pub pass_number: u8,
}

impl PassStartEvent {
    /// Create a pass-start event for the given pass number.
    #[must_use]
    pub fn new(pass_number: u8) -> Self {
        Self { pass_number }
    }
}

/// Event emitted when a render pass ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PassEndEvent {
    /// The pass number that finished rendering.
    pub pass_number: u8,
}

impl PassEndEvent {
    /// Create a pass-end event for the given pass number.
    #[must_use]
    pub fn new(pass_number: u8) -> Self {
        Self { pass_number }
    }
}

/// Event emitted when verify starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VerifyStartEvent;

/// Event emitted when verify ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VerifyEndEvent;

/// Event emitted when resolution starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResolveAttemptEvent {
    /// Template or profile identifier targeted for resolution.
    pub template: String,
}

/// Event emitted after resolution succeeds or fails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResolveOutcomeEvent {
    /// Final resolved path when resolution succeeds.
    pub resolved_path: Option<PathBuf>,
    /// Attempted candidate paths.
    pub attempted_paths: Vec<PathBuf>,
    /// Stable diagnostic code when resolution fails.
    #[serde(serialize_with = "serialize_optional_code")]
    pub code: Option<sc_error::Code>,
}

/// Event emitted after include expansion succeeds or fails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IncludeOutcomeEvent {
    /// Files resolved through include expansion when successful.
    pub resolved_files: Vec<PathBuf>,
    /// Include chain captured for failures.
    pub include_chain: Vec<PathBuf>,
    /// Stable diagnostic code when expansion fails.
    #[serde(serialize_with = "serialize_optional_code")]
    pub code: Option<sc_error::Code>,
}

/// Event emitted after validation finishes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ValidationOutcomeEvent {
    /// Non-fatal diagnostics emitted during validation.
    pub warnings: Vec<Diagnostic>,
    /// Fatal diagnostics emitted during validation.
    pub errors: Vec<Diagnostic>,
}

/// Event emitted after rendering succeeds or fails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RenderOutcomeEvent {
    /// Byte length of the rendered output when rendering succeeds.
    pub rendered_bytes: Option<usize>,
    /// Stable diagnostic code when rendering fails.
    #[serde(serialize_with = "serialize_optional_code")]
    pub code: Option<sc_error::Code>,
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        CompositionObserver, IncludeOutcomeEvent, NoopObserver, ObservationEvent, ObservationSink,
        PassEndEvent, PassStartEvent, RenderOutcomeEvent, ResolveAttemptEvent, ResolveOutcomeEvent,
        ValidationOutcomeEvent, VerifyEndEvent, VerifyStartEvent,
    };

    #[test]
    fn noop_observer_implements_sink_and_observer_traits() {
        fn assert_traits<T: CompositionObserver + ObservationSink>() {}

        assert_traits::<NoopObserver>();
    }

    #[test]
    fn noop_observer_accepts_callbacks_without_side_effects() {
        let mut observer = NoopObserver;
        let resolve_attempt = ResolveAttemptEvent {
            template: "template.md.j2".to_owned(),
        };
        let pass_start = PassStartEvent::new(1);
        let pass_end = PassEndEvent::new(1);
        let verify_start = VerifyStartEvent;
        let verify_end = VerifyEndEvent;
        let resolve_outcome = ResolveOutcomeEvent {
            resolved_path: Some(PathBuf::from("template.md.j2")),
            attempted_paths: vec![PathBuf::from("template.md.j2")],
            code: None,
        };
        let include_outcome = IncludeOutcomeEvent {
            resolved_files: vec![PathBuf::from("template.md.j2")],
            include_chain: Vec::new(),
            code: None,
        };
        let validation_outcome = ValidationOutcomeEvent {
            warnings: Vec::new(),
            errors: Vec::new(),
        };
        let render_outcome = RenderOutcomeEvent {
            rendered_bytes: Some(11),
            code: None,
        };

        observer.on_pass_start(&pass_start);
        observer.on_pass_end(&pass_end);
        observer.on_verify_start(&verify_start);
        observer.on_verify_end(&verify_end);
        observer.on_resolve_attempt(&resolve_attempt);
        observer.on_resolve_outcome(&resolve_outcome);
        observer.on_include_outcome(&include_outcome);
        observer.on_validation_outcome(&validation_outcome);
        observer.on_render_outcome(&render_outcome);
        observer.emit(&ObservationEvent::PassStart(pass_start));
        observer.emit(&ObservationEvent::PassEnd(pass_end));
        observer.emit(&ObservationEvent::VerifyStart(verify_start));
        observer.emit(&ObservationEvent::VerifyEnd(verify_end));
        observer.emit(&ObservationEvent::ResolveAttempt(resolve_attempt));
        observer.emit(&ObservationEvent::ResolveOutcome(resolve_outcome));
        observer.emit(&ObservationEvent::IncludeExpandOutcome(include_outcome));
        observer.emit(&ObservationEvent::ValidationOutcome(validation_outcome));
        observer.emit(&ObservationEvent::RenderOutcome(render_outcome));
    }
}
