//! The compile-time placeholder rule `error_codes!` checks for every row.

use sc_error::__private::placeholders_match as ok;

#[test]
fn every_placeholder_declared_and_every_param_used_matches() {
    assert!(ok("bad {token} at {line}", "", &["token", "line"]));
    assert!(
        ok("{a}", "use {b}", &["a", "b"]),
        "a param may appear only in the hint"
    );
    assert!(
        ok("{a} and {a}", "", &["a"]),
        "a repeated placeholder is one param"
    );
    assert!(ok("pour failed", "", &[]));
}

#[test]
fn a_placeholder_that_is_not_a_param_fails() {
    assert!(!ok("{a} and {zzz}", "", &["a"]));
    assert!(!ok("{a}", "remove {edge}", &["a"]));
}

#[test]
fn a_param_that_appears_in_neither_text_fails() {
    assert!(!ok("{a}", "", &["a", "b"]));
    assert!(!ok("", "", &["a"]));
}

#[test]
fn text_that_is_not_an_identifier_placeholder_is_ignored() {
    assert!(ok("length {1,32} for {a}", "{} {a b} {9a} {open", &["a"]));
    assert!(ok(
        "literal {{name}} is {name}",
        "use {{braces}}",
        &["name"]
    ));
    assert!(
        !ok("literal {{a}}", "", &["a"]),
        "an escaped brace is not a use"
    );
    assert!(ok("}} {a} }", "", &["a"]));
}
