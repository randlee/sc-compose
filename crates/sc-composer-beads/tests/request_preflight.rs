//! Request loading uses the same stage boundary in every adapter.
use sc_composer_beads::{BeadStage, error_stage, parse_request, request_preflight};

#[test]
fn request_loader_failure_gains_stage_without_losing_native_error_data() {
    let error = sc_error::Error::io(
        std::path::Path::new("controlled-request.json"),
        std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "controlled OS refusal",
        ),
    );
    let expected = error.clone().with_detail(BeadStage::Request).to_json();
    let error = request_preflight::<()>(|| Err(error)).unwrap_err();
    assert_eq!(error.to_json(), expected);
    assert_eq!(error_stage(&error), Some(BeadStage::Request));
    assert!(
        std::error::Error::source(&error)
            .unwrap()
            .is::<std::io::Error>()
    );
}

#[test]
fn request_loader_preserves_an_existing_other_stage_document() {
    for (error, stage) in [
        (
            sc_error::Error::argument("output", "a writable path", "controlled")
                .with_detail(BeadStage::Validate),
            BeadStage::Validate,
        ),
        (
            sc_composer_beads::codes::beads_graph_dirty(),
            BeadStage::Repour,
        ),
    ] {
        let expected = error.to_json();
        let error = request_preflight::<()>(|| Err(error)).unwrap_err();
        assert_eq!(error.to_json(), expected);
        assert_eq!(error_stage(&error), Some(stage));
    }
}

#[test]
fn malformed_request_parsing_uses_the_public_request_stage_boundary() {
    let error = parse_request("{").unwrap_err();
    assert_eq!(
        error.code(),
        sc_composer_beads::codes::BEADS_REQUEST_DESERIALIZATION_FAILED
    );
    assert_eq!(error_stage(&error), Some(BeadStage::Request));
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(document["details"]["stage"], "request");
}
