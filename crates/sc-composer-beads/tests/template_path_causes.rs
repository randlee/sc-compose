use std::path::Path;

use sc_composer_beads::{codes, error::template_path_invalid};
use sc_error::Cause;

#[test]
fn template_path_keeps_existing_io_cause_facts() {
    let source = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "controlled denial");
    let error = template_path_invalid(Path::new("workspace"), Some(source.into()));
    assert_eq!(error.code(), codes::BEADS_TEMPLATE_PATH_INVALID);
    assert!(matches!(
        error.fields().cause.as_slice(),
        [Cause::Io { kind, os_error: None, message }]
            if kind == "PermissionDenied" && message == "controlled denial"
    ));
}

#[test]
fn template_path_keeps_the_complete_shared_configuration_error() {
    let path = Path::new("workspace");
    let source = sc_error::Error::io(
        path,
        std::io::Error::new(std::io::ErrorKind::PermissionDenied, "controlled denial"),
    );
    let expected: serde_json::Value = serde_json::from_str(&source.to_json()).unwrap();
    let error = template_path_invalid(path, Some(source.into()));
    assert_eq!(error.code(), codes::BEADS_TEMPLATE_PATH_INVALID);
    let actual: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(actual["cause"], serde_json::json!([expected]));
    assert!(matches!(
        error.fields().cause.as_slice(),
        [Cause::Error { .. }]
    ));
}
