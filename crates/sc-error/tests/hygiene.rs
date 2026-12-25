//! The macros expand to full paths, so nothing at the call site can capture them.

/// No prelude, and local types with the names the expansions need.
#[no_implicit_prelude]
#[allow(
    dead_code,
    non_camel_case_types,
    reason = "the names exist only to shadow"
)]
mod bare {
    struct Option;
    struct Some;
    struct Result;
    struct i32;
    struct usize;
    struct str;
    struct bool;

    ::sc_error::error_codes! {
        classes { BARE = "Declared without a prelude." }
        pub enum Values;
        NAMES(f, error, value: i32, other: str) => BARE, Error, "{f} {error} {value} {other}", "";
        PLAIN(name) wire "BARE.PLAIN" => BARE, Error, "plain {name}", "";
        NUMBERS(a: i32, b: i64, c: u32, d: u64, e: usize, f: f64)
            => BARE, Warning, "{a} {b} {c} {d} {e} {f}", "", description = "numeric types", details { origin: "row" };
        TYPED(a: bool, b: str, c: ulid) => BARE, Warning, "{a} {b} {c}", "";
        VARIANT shares PLAIN => BARE, Error, "variant", "";
    }
    ::sc_error::error_group! {
        pub enum Bare covers ALL {
            Names = NAMES,
            Plain = PLAIN,
            Numbers = NUMBERS,
            Typed = TYPED,
        }
    }
}

#[deny(deprecated)]
mod old {
    sc_error::error_group! {
        /// A deprecated member, and a deprecated group, warn users only.
        #[deprecated]
        pub enum Old covers sc_error::standard::ALL {
            Internal = sc_error::standard::ERR_INTERNAL,
            #[deprecated]
            Argument = sc_error::standard::ERR_ARGUMENT,
            Io = sc_error::standard::ERR_IO,
            Usage = sc_error::standard::ERR_USAGE,
        }
    }
}

#[test]
fn both_macros_work_without_a_prelude_and_among_shadowing_names() {
    let numbers = bare::numbers(-1, -2, 3, 4, 5, 0.5);
    assert_eq!(numbers.to_string(), "-1 -2 3 4 5 0.5");
    assert_eq!(bare::Bare::of(&numbers), Some(bare::Bare::Numbers));
    let names = bare::names("a", "b", 3, "c");
    let values = bare::Values::of(&names).map(|values| values.to_string());
    assert_eq!(values.as_deref(), Some("a b 3 c"));
    let error = bare::typed(true, "x", sc_error::Ulid::from(0));
    assert_eq!(error.to_string(), "true x 00000000000000000000000000");
    assert_eq!(bare::Bare::of(&error), Some(bare::Bare::Typed));
    assert_eq!(bare::Bare::of(&bare::variant()), Some(bare::Bare::Plain));
    assert_eq!(bare::Bare::of_wire("BARE.PLAIN"), Some(bare::Bare::Plain));
}

#[test]
#[allow(deprecated, reason = "the test uses the deprecated group")]
fn a_deprecated_group_still_works() {
    let error = sc_error::Error::usage("x");
    assert_eq!(old::Old::of(&error), Some(old::Old::Usage));
}
