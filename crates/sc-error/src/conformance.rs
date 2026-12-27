//! A complete reference failure and dependency-free adapter conformance checks.

use crate::__private::{ClassRow, CodeRow, class, code};
use crate::error::error;
use crate::{Arg, Detail, Error, Field, Finite};
use std::{error::Error as StdError, fmt, path::Path};

static PROBE_CLASS: ClassRow = ClassRow { name: "PROBE" };
static PROBE_ROW: CodeRow = CodeRow {
    wire: "ERR_CONFORMANCE",
    class: class(&PROBE_CLASS),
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
    error(code(&PROBE_ROW), [Arg::display("default-marker")])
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
