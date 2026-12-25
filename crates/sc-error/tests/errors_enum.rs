//! The enum `error_codes!` generates: values in, values out, and no allocation.

use sc_error::{Error, Ulid};
use std::fmt::Write as _;

mod common;

mod device {
    sc_error::error_codes! {
        classes { DEVICE = "The device failed." }
        /// What a device can report.
        #[no_alloc]
        pub enum DeviceError kind DeviceErrorKind;
        DEVICE_LOST wire "DEVICE.LOST" => DEVICE, Error, "device lost", "Reconnect it.";
        DEVICE_TIMEOUT(status: i32, slot: usize) => DEVICE, Error, "status {status} at slot {slot}, limit {1,32} {{x}}", "Retry {slot}.";
        DEVICE_PHASE(phase: str, id: ulid) => DEVICE, Error, "{phase} {phase} {id}", "";
        DEVICE_RATE(rate: f64, on: bool) => DEVICE, Warning, "rate {rate}", "on {on}";
        DEVICE_SIGNED(value: i64) => DEVICE, Error, "{value}", "";
        DEVICE_UNSIGNED(small: u32, large: u64) => DEVICE, Error, "{small} {large}", "";
        DEVICE_AGAIN shares DEVICE_LOST => DEVICE, Error, "device lost again", "";
    }
}
use device::{DeviceError, DeviceErrorKind};

mod files {
    sc_error::error_codes! {
        classes { FILES }
        pub enum FileError;
        FILE_BAD(name, line: u32, column: u32) => FILES, Error, "{name}:{line}:{column} é", "";
    }
}
use files::FileError;

struct Sink;
impl std::fmt::Write for Sink {
    fn write_str(&mut self, _: &str) -> std::fmt::Result {
        Ok(())
    }
}

fn allocations(run: impl FnOnce()) -> u64 {
    allocation_counter::measure(run).count_total
}

fn poll(status: i32) -> Result<(), DeviceError> {
    Err(DeviceError::DeviceTimeout { status, slot: 3 })
}

fn open() -> Result<(), Error> {
    poll(-7)?;
    Ok(())
}

fn every() -> [DeviceError; 7] {
    [
        DeviceError::DeviceLost {},
        DeviceError::DeviceTimeout {
            status: i32::MIN,
            slot: usize::MAX,
        },
        DeviceError::DevicePhase {
            phase: "open",
            id: Ulid::from(7),
        },
        DeviceError::DeviceRate {
            rate: 59.94,
            on: true,
        },
        DeviceError::DeviceSigned { value: i64::MIN },
        DeviceError::DeviceUnsigned {
            small: u32::MAX,
            large: u64::MAX,
        },
        DeviceError::DeviceAgain {},
    ]
}

#[test]
fn values_survive_the_trip_through_the_shared_error() {
    let error = open().unwrap_err();
    assert_eq!(error.to_string(), "status -7 at slot 3, limit {1,32} {x}");
    match DeviceError::of(&error) {
        Some(DeviceError::DeviceTimeout { status, slot }) => assert_eq!((status, slot), (-7, 3)),
        other => panic!("{other:?}"),
    }
    for value in every() {
        let error = Error::from(value);
        assert_eq!(DeviceError::of(&error), Some(value));
        assert_eq!(
            (error.code(), error.to_string()),
            (value.code(), value.to_string())
        );
    }
}

/// The generator splits a template once, and `Error` reads it again when it is written.
#[test]
fn the_enum_and_the_shared_error_read_braces_the_same_way() {
    mod edges {
        sc_error::error_codes! {
            classes { EDGE }
            pub enum Edge;
            DOUBLED(a: i32) => EDGE, Error, "{{a}} {{{a}}} {{ }} {a}", "";
            CLOSE_AFTER(a: i32) => EDGE, Error, "{a}} }", "";
            CLOSE_BEFORE(a: i32) => EDGE, Error, "}} {a} } {}}", "";
            OPEN_BEFORE(a: i32) => EDGE, Error, "{open {a}", "";
            OPEN_AFTER(a: i32) => EDGE, Error, "{a} {open", "";
            DOUBLED_OPEN(a: i32) => EDGE, Error, "{{{a} {{}", "";
            JSON(a: i32) => EDGE, Error, "{\"k\": {a}}", "";
            NOT_NAMES(a: i32) => EDGE, Error, "{} {a b} { a } {9a} {0} {é} {1,32} {a}", "";
            LETTERS(x_1: str) => EDGE, Error, "é{x_1}é{x_1}{x_1}", "";
            NO_NAMES => EDGE, Error, "{{a}} {} }", "";
        }
    }
    use edges::Edge;
    for (value, want) in [
        (Edge::Doubled { a: 1 }, "{a} {1} { } 1"),
        (Edge::CloseAfter { a: 1 }, "1} }"),
        (Edge::CloseBefore { a: 1 }, "} 1 } {}"),
        (Edge::OpenBefore { a: 1 }, "{open 1"),
        (Edge::OpenAfter { a: 1 }, "1 {open"),
        (Edge::DoubledOpen { a: 1 }, "{1 {}"),
        (Edge::Json { a: 1 }, "{\"k\": 1}"),
        (
            Edge::NotNames { a: 1 },
            "{} {a b} { a } {9a} {0} {é} {1,32} 1",
        ),
        (Edge::Letters { x_1: "{a}" }, "é{a}é{a}{a}"),
        (Edge::NoNames {}, "{a} {} }"),
    ] {
        assert_eq!(value.to_string(), want);
        assert_eq!(Error::from(value).to_string(), want);
    }
}

/// Every template `fill` is tested with, declared as a row of an enum.
#[test]
#[allow(
    clippy::used_underscore_binding,
    reason = "a leading underscore is one of the edge cases"
)]
fn every_fill_edge_case_reads_the_same_in_the_enum_and_the_shared_error() {
    mod cases {
        sc_error::error_codes! {
            classes { CASE }
            pub enum Case;
            EMPTY => CASE, Error, "", "";
            PLAIN => CASE, Error, "plain", "";
            ONE(a: i32) => CASE, Error, "{a}", "";
            ADJACENT(a: i32, b: i32) => CASE, Error, "{a}{b}", "";
            TWICE(a: i32) => CASE, Error, "{a} {a}", "";
            TWO(a: i32, b: i32) => CASE, Error, "{a} {b}", "";
            AGAIN(a: i32, b: i32) => CASE, Error, "{a} {b} {a}", "";
            OTHER_ORDER(a: i32, b: i32) => CASE, Error, "{b} {a}", "";
            ESCAPED => CASE, Error, "{{a}}", "";
            ESCAPED_VALUE(a: i32) => CASE, Error, "{{{a}}}", "";
            DOUBLE_OPEN => CASE, Error, "{{", "";
            DOUBLE_CLOSE => CASE, Error, "}}", "";
            NOTHING => CASE, Error, "{}", "";
            SPACED => CASE, Error, "{ a }", "";
            TWO_WORDS => CASE, Error, "{a b}", "";
            DIGIT => CASE, Error, "{0}", "";
            UNCLOSED => CASE, Error, "{a", "";
            UNOPENED => CASE, Error, "a}", "";
            EXTRA_CLOSE(a: i32) => CASE, Error, "{a}}", "";
            EXTRA_OPEN => CASE, Error, "{{a}", "";
            JSON(a: i32) => CASE, Error, "{\"k\": {a}}", "";
            UNDERSCORE(_x1: i32) => CASE, Error, "{_x1}", "";
            NOT_ASCII => CASE, Error, "{é}", "";
            BETWEEN_LETTERS(a: i32) => CASE, Error, "héllo {a} wörld", "";
            OPEN => CASE, Error, "{", "";
            CLOSE => CASE, Error, "}", "";
            DOUBLE_OPEN_CLOSE => CASE, Error, "{{}", "";
        }
    }
    use cases::Case;
    for (value, want) in [
        (Case::Empty {}, ""),
        (Case::Plain {}, "plain"),
        (Case::One { a: 1 }, "1"),
        (Case::Adjacent { a: 1, b: 2 }, "12"),
        (Case::Twice { a: 1 }, "1 1"),
        (Case::Two { a: 1, b: 2 }, "1 2"),
        (Case::Again { a: 1, b: 2 }, "1 2 1"),
        (Case::OtherOrder { a: 1, b: 2 }, "2 1"),
        (Case::Escaped {}, "{a}"),
        (Case::EscapedValue { a: 1 }, "{1}"),
        (Case::DoubleOpen {}, "{"),
        (Case::DoubleClose {}, "}"),
        (Case::Nothing {}, "{}"),
        (Case::Spaced {}, "{ a }"),
        (Case::TwoWords {}, "{a b}"),
        (Case::Digit {}, "{0}"),
        (Case::Unclosed {}, "{a"),
        (Case::Unopened {}, "a}"),
        (Case::ExtraClose { a: 1 }, "1}"),
        (Case::ExtraOpen {}, "{a}"),
        (Case::Json { a: 1 }, "{\"k\": 1}"),
        (Case::Underscore { _x1: 1 }, "1"),
        (Case::NotAscii {}, "{é}"),
        (Case::BetweenLetters { a: 1 }, "héllo 1 wörld"),
        (Case::Open {}, "{"),
        (Case::Close {}, "}"),
        (Case::DoubleOpenClose {}, "{}"),
    ] {
        assert_eq!(value.to_string(), want);
        assert_eq!(Error::from(value).to_string(), want);
    }
    for (template, _, _) in common::FILL_EDGE_CASES {
        assert!(
            cases::ALL.iter().any(|code| code.message() == *template),
            "no row for the template {template:?}"
        );
    }
}

#[test]
fn text_is_borrowed_from_the_error() {
    let error = files::file_bad("a.toml", 4, 2);
    let Some(FileError::FileBad { name, line, column }) = FileError::of(&error) else {
        panic!("not recognised");
    };
    assert_eq!((name, line, column), ("a.toml", 4, 2));
    let mut read = 0;
    assert_eq!(
        allocations(|| read = FileError::of(&error).map_or(0, |e| e.code().wire().len())),
        0
    );
    assert_eq!(read, 8);
}

#[test]
fn another_library_or_another_declaration_is_none_not_a_wrong_value() {
    mod extended {
        sc_error::error_codes! {
            classes { DEVICE }
            DEVICE_TIMEOUT(status: i32, slot: usize, id: u32) => DEVICE, Error, "{status} {slot} {id}", "";
        }
    }
    macro_rules! other_version {
        ($($params:tt)*) => {{
            sc_error::error_codes! {
                classes { DEVICE }
                DEVICE_TIMEOUT($($params)*) => DEVICE, Error, "{status} {slot}", "";
            }
            device_timeout
        }};
    }
    let reordered = other_version!(slot: usize, status: i32)(1, 2);
    let retyped = other_version!(status: str, slot: usize)("x", 1);
    let same = other_version!(status: i32, slot: usize)(-7, 3);
    let expected = DeviceError::DeviceTimeout {
        status: -7,
        slot: 3,
    };
    assert_eq!(DeviceError::of(&Error::usage("x")), None);
    assert_eq!(DeviceError::of(&reordered), None);
    assert_eq!(DeviceError::of(&retyped), None);
    assert_eq!(DeviceError::of(&same), Some(expected));
    assert_eq!(DeviceError::of(&extended::device_timeout(1, 2, 3)), None);
}

#[test]
fn a_code_named_like_a_keyword_works() {
    mod codes {
        sc_error::error_codes! {
            classes { FLOW }
            pub enum FlowError;
            LOOP(count: u32) => FLOW, Error, "looped {count} times", "";
        }
    }
    let error = codes::r#loop(3);
    assert_eq!(
        codes::FlowError::of(&error),
        Some(codes::FlowError::Loop { count: 3 })
    );
}

#[test]
fn the_kind_has_no_values_and_reads_text() {
    use std::collections::HashSet;
    let kinds: HashSet<_> = every()
        .iter()
        .filter_map(|e| DeviceErrorKind::of_code(e.code()))
        .collect();
    assert_eq!(kinds.len(), DeviceErrorKind::ALL.len());
    assert_eq!(
        DeviceErrorKind::of_wire("DEVICE.LOST"),
        Some(DeviceErrorKind::DeviceLost)
    );
}

#[test]
fn a_no_alloc_enum_never_allocates_in_any_use() {
    for value in every() {
        let count = allocations(|| {
            let value = std::hint::black_box(value);
            write!(Sink, "{value}").unwrap();
            let error = Error::from(value);
            write!(Sink, "{error}").unwrap();
            let copy = error.clone();
            assert_eq!(DeviceError::of(&copy), Some(value));
        });
        assert_eq!(count, 0, "{value:?}");
    }
}

#[test]
fn an_enum_value_never_allocates_even_with_text_and_three_parameters() {
    let count = allocations(|| {
        let value = std::hint::black_box(FileError::FileBad {
            name: "a",
            line: 1,
            column: 2,
        });
        let copy = value;
        write!(Sink, "{copy}").unwrap();
    });
    assert_eq!(count, 0);
}

#[test]
fn a_source_whose_text_is_in_the_message_does_not_panic() {
    let error =
        Error::internal("connect timeout expired").with_source(std::io::Error::other("timeout"));
    assert_eq!(error.with_message("timeout").to_string(), "timeout");
}

/// A status that programs read but the fixed message never shows.
mod refused {
    sc_error::error_codes! {
        classes { DEVICE }
        #[no_alloc]
        #[derive(Eq, Hash)]
        pub enum RefusedError kind RefusedKind;
        DEVICE_REFUSED(#[detail] status: i32 = "The driver's status.") wire "DEVICE.REFUSED"
            => DEVICE, Error, "The device refused.", "Close the other program.";
        DEVICE_SLOT(slot: usize, #[detail] status: i32) => DEVICE, Error, "slot {slot} failed", "";
    }
}

#[test]
fn a_detail_parameter_is_stored_and_read_back_but_not_shown() {
    use refused::RefusedError;
    let value = RefusedError::DeviceRefused { status: -7 };
    assert_eq!(value.to_string(), "The device refused.");
    let error = Error::from(value);
    assert_eq!(
        error.to_json(),
        r#"{"schema":"sc-error/1","code":"DEVICE.REFUSED","class":"DEVICE","severity":"error","message":"The device refused.","details":{"status":-7},"hints":["Close the other program."],"cause":[]}"#
    );
    assert_eq!(RefusedError::of(&error), Some(value));
    assert_eq!(refused::device_refused(-7).to_json(), error.to_json());
    let listed = refused::CATALOG.errors[0].placeholders;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "status");
    assert_eq!(listed[0].description, "The driver's status.");
    let slot = RefusedError::DeviceSlot { slot: 3, status: 9 };
    assert_eq!(slot.to_string(), "slot 3 failed");
    assert_eq!(RefusedError::of(&Error::from(slot)), Some(slot));
    for value in [value, slot] {
        let count = allocations(|| {
            let error = Error::from(std::hint::black_box(value));
            write!(Sink, "{error}").unwrap();
            assert_eq!(RefusedError::of(&error.clone()), Some(value));
        });
        assert_eq!(count, 0, "{value:?}");
    }
}

#[test]
fn a_derive_on_the_enum_does_not_reach_the_kind_enum() {
    use refused::{RefusedError, RefusedKind};
    let value = RefusedError::DeviceRefused { status: 1 };
    let set = std::collections::HashSet::from([value, value]);
    assert_eq!(set.len(), 1);
    let kinds = std::collections::HashSet::from([RefusedKind::DeviceRefused]);
    assert!(kinds.contains(&RefusedKind::of(&Error::from(value)).unwrap()));
}

#[cfg(target_pointer_width = "64")]
#[test]
fn an_enum_value_with_a_status_and_an_index_is_16_bytes() {
    assert_eq!(size_of::<refused::RefusedError>(), 16);
}

/// Classes, codes and parameters with the same names, also those of the generated variables.
#[allow(non_upper_case_globals, reason = "a class text can be lower case")]
mod named_alike {
    sc_error::error_codes! {
        classes { ROW, SELF, code, error, f, member, status, r#type, value, wire }
        pub enum AlikeError kind AlikeKind;
        STATUS_BAD(status: i32, #[detail] r#type: u32) => status, Error, "status {status}", "";
        SLOT(slot: usize) => value, Error, "slot {slot}", "";
        LOOP(r#loop) => wire, Error, "loop {loop}", "";
        TYPE_BAD => r#type, Error, "type", "", details { r#type: "x" };
        ERROR_BAD(error: str, value) => error, Error, "{error} {value}", "See {value}.";
    }
}

#[test]
fn classes_parameters_and_codes_can_have_the_same_name() {
    use named_alike::{AlikeError, AlikeKind};
    let status = AlikeError::StatusBad {
        status: 5,
        r#type: 6,
    };
    assert_eq!(status.to_string(), "status 5");
    let error = Error::from(status);
    assert_eq!(error.class(), named_alike::status);
    assert!(
        error
            .to_json()
            .contains(r#""details":{"status":5,"type":6}"#)
    );
    assert_eq!(AlikeError::of(&error), Some(status));
    assert_eq!(AlikeKind::of(&error), Some(AlikeKind::StatusBad));
    assert_eq!(named_alike::status_bad(5, 6).to_json(), error.to_json());
    assert_eq!(
        Error::from(AlikeError::Slot { slot: 1 }).to_string(),
        "slot 1"
    );
    assert_eq!(named_alike::slot(1).to_string(), "slot 1");
    let error = Error::from(AlikeError::Loop { r#loop: "x" });
    assert_eq!(error.to_string(), "loop x");
    let json = named_alike::type_bad().to_json();
    assert!(json.contains(r#""class":"type""#), "{json}");
    assert!(json.contains(r#""details":{"type":"x"}"#), "{json}");
    let error = named_alike::error_bad("e", 7);
    let value = AlikeError::ErrorBad {
        error: "e",
        value: "7",
    };
    assert_eq!(AlikeError::of(&error), Some(value));
    assert_eq!(Error::from(value).to_json(), error.to_json());
}
