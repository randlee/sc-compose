//! The dependency-free document and its structured reader.

use sc_error::{Cause, Detail, Error, Field, Finite, standard};
use std::{error::Error as StdError, fmt, path::Path};

#[derive(Debug)]
struct Probe(&'static str);
impl Detail for Probe {
    fn field(&self) -> (&'static str, Field) {
        ("probe", self.0.into())
    }
}
#[derive(Debug)]
struct Other(Box<dyn StdError + Send + Sync>);
impl fmt::Display for Other {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("outer operation")
    }
}
impl StdError for Other {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(self.0.as_ref())
    }
}

#[test]
fn standard_codes_have_the_four_wires_and_corrective_hints() {
    assert_eq!(
        standard::ALL
            .iter()
            .map(|code| code.wire())
            .collect::<Vec<_>>(),
        ["ERR_INTERNAL", "ERR_ARGUMENT", "ERR_IO", "ERR_USAGE"]
    );
    assert!(sc_error::empty_hints(&[standard::ALL]).is_empty());
    assert_eq!(standard::CLASSES.len(), 4);
}

#[test]
fn helpers_fill_structured_fields_and_keep_default_and_custom_text() {
    let error = Error::argument("format", "json", "xml");
    assert_eq!(error.code(), standard::ERR_ARGUMENT);
    assert_eq!(error.message(), "argument `format` must be json; got xml");
    assert_eq!(
        error.fields().details,
        vec![(
            "argument",
            Field::Object(vec![
                ("name".into(), "format".into()),
                ("expected".into(), "json".into()),
                ("given".into(), "xml".into()),
            ])
        )]
    );
    assert_eq!(Error::usage("select a mode").code(), standard::ERR_USAGE);
    assert_eq!(Error::internal("invariant").code(), standard::ERR_INTERNAL);
    assert_eq!(
        Error::usage("select a mode").message(),
        "usage error: select a mode"
    );
    assert_eq!(
        Error::usage("select a mode")
            .with_message("custom")
            .message(),
        "custom"
    );
}

#[test]
fn io_requires_a_path_and_keeps_kind_and_os_error() {
    let error = Error::io(
        Path::new("missing-input"),
        std::io::Error::from_raw_os_error(2),
    );
    assert_eq!(error.code(), standard::ERR_IO);
    assert_eq!(
        error.fields().details,
        [("path", Field::from("missing-input"))]
    );
    assert!(StdError::source(&error).unwrap().is::<std::io::Error>());
    assert!(
        matches!(&error.fields().cause[0], Cause::Io { kind, os_error: Some(2), .. } if kind == "NotFound")
    );
    assert!(!error.to_json().contains("\"io\":"));
}

#[test]
fn io_message_names_the_path_not_the_kind() {
    let source = std::io::Error::from(std::io::ErrorKind::NotFound);
    let source_text = source.to_string();
    let error = Error::io(Path::new("missing-input"), source);
    assert!(error.message().contains("missing-input"));
    assert!(!error.message().contains(&source_text));
}

#[test]
fn repeated_field_keys_replace_in_place_and_typed_details_replace_fields() {
    let error = Error::internal("operation")
        .with_field("probe", "old")
        .with_field("second", true)
        .with_field("probe", "updated");
    assert_eq!(
        error.fields().details,
        [
            ("probe", Field::from("updated")),
            ("second", Field::Bool(true))
        ]
    );
    let error = error.with_detail(Probe("typed"));
    assert_eq!(
        error.fields().details,
        [
            ("probe", Field::from("typed")),
            ("second", Field::Bool(true))
        ]
    );
    assert_eq!(error.detail::<Probe>().unwrap().0, "typed");
    let replaced = error.with_detail(Probe("last"));
    assert_eq!(replaced.fields().details[0].1, Field::from("last"));
}

#[test]
fn fields_escape_quotes_controls_and_preserve_non_ascii_and_null() {
    assert_eq!(
        Field::from("\"\\\n\r\t\x08\x0c\0é😀").to_json(),
        "\"\\\"\\\\\\n\\r\\t\\u0008\\u000c\\u0000é😀\""
    );
    assert_eq!(Field::Null.to_json(), "null");
    assert_eq!(Field::from(None::<String>), Field::Null);
    assert_eq!(Field::from(Some(7_i64)), Field::Int(7));
    assert_eq!(
        Field::from(usize::MAX),
        Field::UInt(u64::try_from(usize::MAX).unwrap())
    );
    assert_eq!(Field::from(Path::new("a/b")), Field::from("a/b"));
}

#[test]
fn numeric_fields_and_runtime_object_keys_round_trip_without_coercion() {
    let key = ["runtime", "key"].join("-");
    let number = Finite::new(0.1).unwrap();
    assert_eq!(number.get().to_bits(), 0.1_f64.to_bits());
    let field = Field::Object(vec![(
        key.into(),
        Field::List(vec![
            Field::Int(i64::MIN),
            Field::UInt(u64::MAX),
            Field::Float(number),
        ]),
    )]);
    assert_eq!(
        field.to_json(),
        "{\"runtime-key\":[-9223372036854775808,18446744073709551615,0.1]}"
    );
    assert_eq!(Field::Float(Finite::new(1.0).unwrap()).to_json(), "1.0");
    assert_eq!(Field::Float(Finite::new(-0.0).unwrap()).to_json(), "-0.0");
    assert_eq!(Finite::new(f64::NAN), None);
    assert_eq!(Finite::new(f64::INFINITY), None);
    assert_eq!(Finite::new(f64::NEG_INFINITY), None);
}

#[test]
fn document_key_order_is_fixed_and_hints_end_with_the_row_hint() {
    let error = Error::argument("a", "b", "c")
        .with_hint("first")
        .with_hint("second");
    assert_eq!(error.fields().hints, ["first", "second", "Pass `a` as b."]);
    assert_eq!(
        error.to_json(),
        "{\"schema\":\"sc-error/1\",\"code\":\"ERR_ARGUMENT\",\"class\":\"ARGUMENT\",\"severity\":\"error\",\"message\":\"argument `a` must be b; got c\",\"details\":{\"argument\":{\"name\":\"a\",\"expected\":\"b\",\"given\":\"c\"}},\"hints\":[\"first\",\"second\",\"Pass `a` as b.\"],\"cause\":[]}"
    );
}

#[test]
fn cause_io_at_depth_keeps_its_kind_without_inventing_an_os_code() {
    let source = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    let error = Error::internal("request rejected").with_source(Other(Box::new(source)));
    let fields = error.fields();
    assert_eq!(fields.cause.len(), 2);
    assert!(matches!(&fields.cause[0], Cause::Other { message } if message == "outer operation"));
    assert!(
        matches!(&fields.cause[1], Cause::Io { kind, os_error: None, .. } if kind == "PermissionDenied")
    );
    assert!(error.to_json().contains("\"os_error\":null"));
}

#[test]
fn cause_error_embeds_its_full_document_and_stops_outer_traversal() {
    let inner = Error::argument("path", "file", "directory")
        .with_detail(Probe("inner"))
        .with_hint("choose a file")
        .with_source(std::io::Error::from_raw_os_error(2));
    let nested = inner.to_json();
    let outer = Error::usage("cannot complete request").with_source(inner);
    let fields = outer.fields();
    assert_eq!(fields.cause.len(), 1);
    assert!(
        matches!(&fields.cause[0], Cause::Error { class, code, message, document } if *class == standard::ARGUMENT && *code == standard::ERR_ARGUMENT && message == "argument `path` must be file; got directory" && document == &nested)
    );
    assert!(
        outer
            .to_json()
            .ends_with(&format!("\"cause\":[{nested}]}}"))
    );
}

#[test]
fn from_panic_preserves_both_string_payloads_and_types_unknown_payloads() {
    assert_eq!(
        Error::from_panic(&"borrowed").message(),
        "internal error: borrowed"
    );
    assert_eq!(
        Error::from_panic(&String::from("owned")).message(),
        "internal error: owned"
    );
    assert_eq!(
        Error::from_panic(&7_u8).message(),
        "internal error: non-string panic"
    );
}

#[test]
fn empty_hints_reports_only_the_empty_row() {
    mod codes {
        sc_error::error_codes! {
            classes { TEST }
            ERR_EMPTY as err_empty() => TEST, Error, "empty", "";
            ERR_GUIDED as err_guided() => TEST, Error, "guided", "correct the input";
        }
    }
    assert_eq!(sc_error::empty_hints(&[codes::ALL]), ["ERR_EMPTY"]);
    assert_eq!(codes::err_empty().code(), codes::ERR_EMPTY);
    assert_eq!(codes::err_guided().code(), codes::ERR_GUIDED);
    assert_eq!(codes::CATALOG.errors.len(), 2);
}

#[test]
fn http_body_is_the_library_document() {
    let failure = || Error::argument("format", "json or yaml", "xml");
    let error = failure();
    let status = if error.class() == standard::INTERNAL {
        500
    } else {
        400
    };
    assert_eq!(status, 400);
    assert_eq!(error.to_json(), failure().to_json());
}

#[cfg(feature = "conformance")]
#[test]
fn full_failure_document_is_stable_and_keeps_each_marker_under_its_key() {
    let document = sc_error::conformance::full_failure().to_json();
    assert_eq!(document, sc_error::conformance::full_failure().to_json());
    for fragment in [
        r#""message":"custom-message-marker""#,
        r#""uint":18446744073709551615"#,
        r#""object":{"key":"object-marker"}"#,
        r#""hints":["occurrence-first-marker","occurrence-second-marker","probe-row-hint"]"#,
        r#"{"message":"outer-cause-marker"}"#,
        r#""details":{"path":"nested-path-marker","probe":"nested-typed-marker"}"#,
    ] {
        assert!(document.contains(fragment), "{fragment} in {document}");
    }
}

/// Adapters compare this document, so a new key here changes their contract.
#[cfg(feature = "conformance")]
#[test]
fn full_failure_has_exactly_these_details() {
    let error = sc_error::conformance::full_failure();
    let keys: Vec<_> = error.fields().details.iter().map(|(key, _)| *key).collect();
    assert_eq!(
        keys,
        [
            "null", "text", "int", "uint", "float", "bool", "list", "object", "probe"
        ]
    );
}

#[test]
fn io_cause_document_with_and_without_os_error() {
    let with = Error::internal("x").with_source(std::io::Error::from_raw_os_error(2));
    let message = std::io::Error::from_raw_os_error(2).to_string();
    let quoted = Field::from(message.as_str()).to_json();
    assert!(with.to_json().ends_with(&format!(
        r#""cause":[{{"message":{quoted},"kind":"NotFound","os_error":2}}]}}"#
    )));
    let without = Error::internal("x").with_source(std::io::Error::other("gone"));
    assert!(
        without
            .to_json()
            .ends_with(r#""cause":[{"message":"gone","kind":"Other","os_error":null}]}"#)
    );
}

#[test]
fn usize_max_renders_as_its_own_digits() {
    assert_eq!(Field::from(usize::MAX).to_json(), usize::MAX.to_string());
}

mod static_detail_rows {
    sc_error::error_codes! {
        classes { EXAMPLE }
        EXAMPLE_STAGE as example_stage() => EXAMPLE, Error, "failure", "retry", details { stage: "validate", origin: "fixture" };
    }
}

#[test]
fn code_row_static_details_yield_to_occurrence_fields() {
    let error = static_detail_rows::example_stage();
    let document = error.to_json();
    assert!(document.contains(r#""details":{"stage":"validate","origin":"fixture"}"#));
    let overridden = static_detail_rows::example_stage().with_field("stage", "render");
    let document = overridden.to_json();
    assert!(document.contains(r#""details":{"stage":"render","origin":"fixture"}"#));
    assert_eq!(document.matches(r#""stage":"#).count(), 1);
}
