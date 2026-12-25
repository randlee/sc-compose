//! Typed row parameters: what a constructor takes, and how the value is shown.

use sc_error::{Error, Field, Finite, Ulid};

mod codes {
    sc_error::error_codes! {
        classes { DEVICE }
        STATUS as status(status: i32) => DEVICE, Error, "status {status}", "Look up {status}.";
        SIGNED as signed(value: i64) => DEVICE, Error, "{value}", "";
        BITS as bits(value: u32) => DEVICE, Error, "{value}", "";
        COUNT as count(value: u64) => DEVICE, Error, "{value}", "";
        INDEX as index(value: usize) => DEVICE, Error, "{value}", "";
        READY as ready(value: bool) => DEVICE, Error, "{value}", "";
        RATE as rate(value: f64) => DEVICE, Error, "{value}", "";
        STAMP as stamp(value: ulid) => DEVICE, Error, "{value}", "";
        PHASE as phase(value: str, index: i32) => DEVICE, Error, "{value} {index}", "";
        MANY as many(path, a: i64, b: "number", c: bool) => DEVICE, Error, "{path} {a} {b} {c}", "",
            details { a: "row", origin: "table" };
    }
}

/// The message and the single detail of a one-parameter error.
fn shown(error: &Error) -> (String, Field) {
    let mut details = error.fields().details;
    assert_eq!(details.len(), 1, "{details:?}");
    (error.to_string(), details.remove(0).1)
}

#[test]
fn integers_are_taken_without_a_cast_and_widen_exactly() {
    for value in [i32::MIN, -7, i32::MAX] {
        let expected = (format!("status {value}"), Field::Int(value.into()));
        assert_eq!(shown(&codes::status(value)), expected);
    }
    for value in [i64::MIN, i64::MAX] {
        assert_eq!(
            shown(&codes::signed(value)),
            (value.to_string(), Field::Int(value))
        );
    }
    let max = u32::MAX;
    assert_eq!(
        shown(&codes::bits(max)),
        (max.to_string(), Field::UInt(max.into()))
    );
    let max = u64::MAX;
    assert_eq!(
        shown(&codes::count(max)),
        (max.to_string(), Field::UInt(max))
    );
    let max = usize::MAX;
    let (text, field) = shown(&codes::index(max));
    assert_eq!((text, field.to_json()), (max.to_string(), max.to_string()));
}

#[test]
fn finite_floats_are_numbers_in_details() {
    for (value, text, json) in [
        (59.94, "59.94", "59.94"),
        (2.0, "2", "2.0"),
        (-0.5, "-0.5", "-0.5"),
        (0.1, "0.1", "0.1"),
        (1e21, "1000000000000000000000", "1e21"),
    ] {
        let (message, field) = shown(&codes::rate(value));
        assert_eq!(message, text);
        assert_eq!(field, Field::Float(Finite::new(value).unwrap()));
        assert_eq!(field.to_json(), json);
    }
}

#[test]
fn floats_that_json_cannot_hold_become_text_in_details() {
    for (value, text) in [
        (f64::NAN, "NaN"),
        (f64::INFINITY, "inf"),
        (f64::NEG_INFINITY, "-inf"),
    ] {
        assert_eq!(shown(&codes::rate(value)), (text.to_owned(), text.into()));
    }
}

#[test]
fn a_ulid_is_shown_as_its_26_characters() {
    for (value, text) in [
        (0, "00000000000000000000000000"),
        (
            0x0156_3E3A_B5D3_D676_4C61_EFB9_9302_BD5B,
            "01ARZ3NDEKTSV4RRFFQ69G5FAV",
        ),
        (u128::MAX, "7ZZZZZZZZZZZZZZZZZZZZZZZZZ"),
    ] {
        let error = codes::stamp(Ulid::from(value));
        assert_eq!(shown(&error), (text.to_owned(), text.into()));
    }
}

#[test]
fn booleans_and_static_text_keep_their_kind() {
    assert_eq!(
        shown(&codes::ready(true)),
        ("true".to_owned(), Field::Bool(true))
    );
    let error = codes::phase("open", -1);
    assert_eq!(error.message(), "open -1");
    assert_eq!(
        error.fields().details,
        [("value", "open".into()), ("index", Field::Int(-1))]
    );
}

#[test]
fn the_hint_uses_typed_values_too() {
    assert_eq!(codes::status(5).fields().hints, ["Look up 5."]);
}

#[test]
fn a_caller_detail_wins_over_a_typed_value_which_wins_over_the_row() {
    let error = codes::many("p", 1, 2, true);
    assert_eq!(error.message(), "p 1 2 true");
    assert_eq!(
        error.fields().details,
        [
            ("a", Field::Int(1)),
            ("c", Field::Bool(true)),
            ("origin", "table".into())
        ],
        "untyped parameters stay out of the details",
    );
    let error = error.with_field("a", "caller");
    assert_eq!(error.message(), "p 1 2 true");
    assert_eq!(
        error.fields().details,
        [
            ("a", "caller".into()),
            ("c", Field::Bool(true)),
            ("origin", "table".into())
        ]
    );
}

#[test]
fn attachments_keep_the_typed_values() {
    let error = codes::phase("open", 4)
        .with_hint("first")
        .with_field("x", true);
    assert_eq!(error.message(), "open 4");
    assert_eq!(
        error.to_json(),
        r#"{"schema":"sc-error/1","code":"PHASE","class":"DEVICE","severity":"error","message":"open 4","details":{"x":true,"value":"open","index":4},"hints":["first",""],"cause":[]}"#
    );
}

#[test]
fn the_catalog_names_the_declared_type() {
    let kinds: Vec<_> = codes::CATALOG
        .errors
        .iter()
        .flat_map(|entry| entry.placeholders.iter().map(|doc| doc.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            "i32", "i64", "u32", "u64", "usize", "bool", "f64", "ulid", "str", "i32", "", "i64",
            "number", "bool"
        ]
    );
    assert_eq!(codes::ALL.len(), codes::CATALOG.errors.len());
}

/// Shows whatever the cell holds at that moment.
struct Shown<'a>(&'a std::cell::Cell<i32>);
impl std::fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.get().fmt(f)
    }
}

#[test]
fn an_untyped_value_is_captured_when_the_error_is_created() {
    let state = std::cell::Cell::new(1);
    let error = codes::many(Shown(&state), 5, Shown(&state), true);
    state.set(2);
    assert_eq!(error.to_string(), "1 5 1 true");
    assert_eq!(error.message(), "1 5 1 true");
}
