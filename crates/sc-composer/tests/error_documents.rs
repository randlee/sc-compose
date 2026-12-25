//! One real document for each way to build an error.
//!
//! `scripts/tests/test_error_schemas.py` validates the same file against the published schema, so
//! the writer and the schema cannot disagree. Add a case here for every new way to build an error.

use sc_error::{Error, Field, Finite, Ulid, standard};
use serde_json::{Value, json};
use std::path::Path;

mod rows {
    sc_error::error_codes! {
        classes { ROW }
        pub enum RowError;
        PLAIN => ROW, Error, "plain", "Do this.";
        NO_HINT => ROW, Warning, "no hint", "";
        ONLY_HINT(advice) => ROW, Error, "advice", "{advice}";
        TEXT(name) => ROW, Info, "text {name}", "Look at {name}.";
        TYPED(a: i32, b: u64) wire "ROW.TYPED" => ROW, Error, "typed {a} {b}", "";
        MORE(a: f64, b: bool, c: str, d: ulid) => ROW, Error, "more {a} {b} {c} {d}", "";
        DETAIL(#[detail] status: i32) => ROW, Error, "fixed", "", details { origin: "row" };
    }
}

#[derive(Debug)]
struct Place;

impl sc_error::Detail for Place {
    fn field(&self) -> (&'static str, Field) {
        ("place", Field::Object(vec![("line".into(), 3_i64.into())]))
    }
}

fn cases() -> Vec<(&'static str, Error)> {
    use rows::RowError;
    let other: Box<dyn std::error::Error + Send + Sync> = "other".into();
    let missing = || std::io::Error::from_raw_os_error(2);
    vec![
        ("constructor", rows::plain()),
        ("constructor without a hint", rows::no_hint()),
        ("constructor with text", rows::text("\"x\"\n\u{1}é")),
        (
            "enum with typed values",
            RowError::Typed {
                a: i32::MIN,
                b: u64::MAX,
            }
            .into(),
        ),
        (
            "enum with four values",
            RowError::More {
                a: f64::NAN,
                b: true,
                c: "c",
                d: Ulid::from(0),
            }
            .into(),
        ),
        ("enum with a detail", RowError::Detail { status: -7 }.into()),
        ("run-time code", Error::from_code(rows::PLAIN, "message")),
        (
            "run-time code without a hint",
            Error::from_code(rows::NO_HINT, "message"),
        ),
        (
            "run-time code whose hint needs values",
            Error::from_code(rows::TEXT, "message"),
        ),
        (
            "run-time ERR_ARGUMENT",
            Error::from_code(standard::ERR_ARGUMENT, "message"),
        ),
        ("internal", Error::internal("detail")),
        ("panic with text", Error::from_panic(&"boom")),
        ("panic without text", Error::from_panic(&7)),
        ("argument", Error::argument("name", "a number", "big")),
        ("usage", Error::usage("detail")),
        ("io", Error::io(Path::new("input"), missing())),
        ("with an empty hint", rows::plain().with_hint("")),
        ("constructor whose hint is empty", rows::only_hint("")),
        ("with a hint", rows::no_hint().with_hint("Try again.")),
        ("with a typed detail", rows::plain().with_detail(Place)),
        (
            "with another class",
            rows::plain().with_class(standard::USAGE),
        ),
        (
            "with another message",
            rows::typed(1, 2).with_message("replaced"),
        ),
        (
            "with fields",
            rows::plain()
                .with_field("null", Field::Null)
                .with_field("yes", true)
                .with_field("int", i64::MIN)
                .with_field("uint", Field::UInt(u64::MAX))
                .with_field("float", Field::Float(Finite::new(0.5).unwrap()))
                .with_field("text", "text")
                .with_field("list", vec!["a".to_owned(), "b".to_owned()]),
        ),
        ("source: io", rows::plain().with_source(missing())),
        ("source: other", rows::plain().with_source(other)),
        (
            "source: an error without a hint",
            rows::plain().with_source(rows::no_hint().with_source(rows::text("deep"))),
        ),
    ]
}

#[test]
fn the_sample_documents_are_what_the_library_writes() {
    let mut actual = serde_json::Map::new();
    for (name, error) in cases() {
        let mut document: Value = serde_json::from_str(&error.to_json()).unwrap();
        // The operating system words this one.
        if document["cause"][0]["os_error"] == 2 {
            document["cause"][0]["message"] = json!("not found");
        }
        assert!(actual.insert(name.into(), document).is_none(), "{name}");
    }
    let sample: Value = serde_json::from_str(include_str!(
        "../../sc-error/tests/fixtures/documents.sample.json"
    ))
    .unwrap();
    assert_eq!(Value::Object(actual), sample);
}
