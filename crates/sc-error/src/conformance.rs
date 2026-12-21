//! A complete reference failure and dependency-free adapter conformance checks.

use crate::{Detail, Error, Field, Finite};
use std::{error::Error as StdError, fmt, path::Path};

static PROBE_CLASS: crate::ClassRow = crate::ClassRow { name: "PROBE" };
static PROBE_ROW: crate::CodeRow = crate::CodeRow {
    wire: "ERR_CONFORMANCE",
    class: crate::Class::new(&PROBE_CLASS),
    severity: crate::Severity::Error,
    message: "probe: {detail}",
    hint: "probe-row-hint",
    params: &["detail"],
    details: &[],
    shares_wire: false,
};

#[derive(Debug)]
struct ProbeDetail(&'static str);
impl Detail for ProbeDetail {
    fn field(&self) -> (&'static str, Field) {
        ("probe", self.0.into())
    }
}
#[derive(Debug)]
struct Other(Error);
impl fmt::Display for Other {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("outer-cause-marker")
    }
}
impl StdError for Other {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&self.0)
    }
}

/// Paths and unique values which each surface must preserve under their own keys.
pub const MARKERS: &[(&str, &str)] = &[
    ("message", "custom-message-marker"),
    ("details.null", "null"),
    ("details.text", "text-marker"),
    ("details.int", "-7123"),
    ("details.uint", "18446744073709551615"),
    ("details.float", "0.1"),
    ("details.bool", "true"),
    ("details.list.0", "list-marker"),
    ("details.object.key", "object-marker"),
    ("details.probe", "typed-marker"),
    ("hints.0", "occurrence-first-marker"),
    ("hints.1", "occurrence-second-marker"),
    ("hints.2", "probe-row-hint"),
    ("cause.0.message", "outer-cause-marker"),
    ("cause.1.details.probe", "nested-typed-marker"),
    ("cause.1.hints.0", "nested-hint-marker"),
    ("cause.1.details.path", "nested-path-marker"),
];

/// Builds every field variant, ordered hints and Other → Error → real ENOENT causes.
///
/// # Panics
/// Asserts that the fixed conformance float is finite.
#[must_use]
pub fn full_failure() -> Error {
    let nested = Error::io(
        Path::new("nested-path-marker"),
        std::io::Error::from_raw_os_error(2),
    )
    .with_detail(ProbeDetail("nested-typed-marker"))
    .with_hint("nested-hint-marker");
    // This reusable test fixture deliberately asserts its fixed finite input.
    let float = Field::Float(Finite::new(0.1).expect("finite conformance constant"));
    Error::new(crate::Code::new(&PROBE_ROW), &[&"default-marker"])
        .with_message("custom-message-marker")
        .with_hint("occurrence-first-marker")
        .with_hint("occurrence-second-marker")
        .with_field("null", Field::Null)
        .with_field("text", "text-marker")
        .with_field("int", -7123_i64)
        .with_field("uint", Field::UInt(u64::MAX))
        .with_field("float", float)
        .with_field("bool", true)
        .with_field("list", vec!["list-marker"])
        .with_field(
            "object",
            Field::Object(vec![("key".into(), "object-marker".into())]),
        )
        .with_detail(ProbeDetail("typed-marker"))
        .with_source(Other(nested))
}

/// Checks that a surface emits the complete canonical reference document.
///
/// # Errors
/// Returns a mismatch diagnostic when any byte differs from the reference.
pub fn assert_complete(document: &str) -> Result<(), Vec<String>> {
    if document == full_failure().to_json() {
        Ok(())
    } else {
        Err(vec![
            "document differs from the complete reference".to_owned(),
        ])
    }
}

/// Asserts byte equality after the surface caller's declared fixed normalization.
///
/// # Panics
/// Panics when the two surface documents differ; this is an adapter test assertion.
pub fn assert_equal(a: &str, b: &str) {
    assert_eq!(a, b, "error surface documents differ");
}
