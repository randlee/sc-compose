//! `error_codes!` expands to full paths, so nothing at the call site can capture them.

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
        PLAIN as plain(name) wire "BARE.PLAIN" => BARE, Error, "plain {name}", "";
        NUMBERS as numbers(a: i32, b: i64, c: u32, d: u64, e: usize, f: f64)
            => BARE, Warning, "{a} {b} {c} {d} {e} {f}", "", description = "numeric types", details { origin: "row" };
        TYPED as typed(a: bool, b: str, c: ulid) => BARE, Warning, "{a} {b} {c}", "";
        VARIANT as variant() shares PLAIN => BARE, Error, "variant", "";
    }
}

#[test]
fn error_codes_works_without_a_prelude_and_among_shadowing_names() {
    let numbers = bare::numbers(-1, -2, 3, 4, 5, 0.5);
    assert_eq!(numbers.to_string(), "-1 -2 3 4 5 0.5");
    let error = bare::typed(true, "x", sc_error::Ulid::from(0));
    assert_eq!(error.to_string(), "true x 00000000000000000000000000");
}
