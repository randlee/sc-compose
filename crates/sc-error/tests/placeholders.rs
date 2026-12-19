//! The compile-time placeholder rule `error_codes!` checks for every row.

use sc_error::__private::placeholders_match as ok;

mod common;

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

#[test]
fn const_and_runtime_placeholder_scanners_agree_on_fill_edge_cases() {
    for (template, _, _) in common::FILL_EDGE_CASES {
        let rendered = sc_error::fill(template, &[] as &[&dyn std::fmt::Display]);
        let mut names = Vec::new();
        let mut rest = rendered.as_str();
        while let Some((before, marker)) = rest.split_once("<missing:") {
            let _ = before;
            let Some((name, after)) = marker.split_once('>') else {
                break;
            };
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
            rest = after;
        }
        let params: Vec<&str> = names.iter().map(String::as_str).collect();
        assert!(ok(template, "", &params), "template {template:?}");
        for omitted in 0..names.len() {
            let params: Vec<&str> = names
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != omitted)
                .map(|(_, name)| name.as_str())
                .collect();
            assert!(
                !ok(template, "", &params),
                "template {template:?} accepted omission of {:?}",
                names[omitted]
            );
        }
    }
}
