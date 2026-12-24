//! Codes and classes are compared and hashed by their text.

use sc_error::{Severity, conflicting_classes, duplicate_wires};
use std::collections::HashMap;

/// The same declaration twice, as two versions of one library in a build.
macro_rules! library {
    ($name:ident, $meaning:literal, $message:literal) => {
        mod $name {
            sc_error::error_codes! {
                classes { SAME = $meaning, ONLY_NAMED }
                SAME_CODE as same_code() wire "SAME.CODE" => SAME, Error, $message, "";
                VARIANT as variant() shares SAME_CODE => ONLY_NAMED, Warning, "variant", "";
            }
        }
    };
}
library!(old, "What failed.", "old message");
library!(new, "What failed.", "new message");
library!(other, "Something else.", "other message");

#[test]
fn codes_and_classes_with_one_text_are_equal_across_copies() {
    assert!(!old::SAME_CODE.same_row(new::SAME_CODE), "separate rows");
    assert_eq!(old::SAME_CODE, new::SAME_CODE);
    assert_eq!(old::SAME, new::SAME);
    assert_ne!(old::SAME, old::ONLY_NAMED);
    assert_ne!(old::SAME_CODE, sc_error::standard::ERR_IO);
    assert_eq!(old::same_code().code(), new::same_code().code());
}

#[test]
fn hashes_follow_the_text() {
    let mut classes = HashMap::from([(old::SAME, 1), (old::ONLY_NAMED, 2)]);
    assert_eq!(classes.insert(new::SAME, 3), Some(1));
    assert_eq!(classes.len(), 2);
    let mut codes = HashMap::from([(old::SAME_CODE, "old")]);
    assert_eq!(codes.insert(new::SAME_CODE, "new"), Some("old"));
    assert_eq!(codes.len(), 1);
}

#[test]
fn a_variant_equals_its_base_and_only_same_row_tells_them_apart() {
    assert_eq!(old::VARIANT, old::SAME_CODE);
    assert_eq!(
        old::VARIANT.wire(),
        "SAME.CODE",
        "a dotted base is shared too"
    );
    assert!(!old::VARIANT.same_row(old::SAME_CODE));
    assert!(old::VARIANT.same_row(old::variant().code()));
    assert_eq!(old::variant().class(), old::ONLY_NAMED);
}

#[test]
fn debug_and_display_name_the_row() {
    assert_eq!(format!("{:?}", old::SAME), "Class(SAME)");
    assert_eq!(old::SAME.to_string(), "SAME");
    assert_eq!(format!("{:?}", old::SAME_CODE), "Code(SAME.CODE)");
    assert_eq!(old::SAME_CODE.to_string(), "SAME.CODE");
}

#[test]
fn severity_spellings() {
    assert_eq!(Severity::Error.as_str(), "error");
    assert_eq!(Severity::Warning.to_string(), "warning");
    assert_eq!(Severity::Info.as_str(), "info");
}

#[test]
fn duplicate_wires_flags_undeclared_repeats() {
    assert_eq!(
        duplicate_wires(&[&[old::SAME_CODE, new::SAME_CODE]]),
        ["SAME.CODE"]
    );
    assert_eq!(
        duplicate_wires(&[&[old::SAME_CODE], &[new::SAME_CODE]]),
        ["SAME.CODE"]
    );
    assert!(duplicate_wires(&[old::ALL]).is_empty());
}

#[test]
fn conflicting_classes_accepts_one_shared_meaning_only() {
    assert!(conflicting_classes(&[old::CATALOG]).is_empty());
    assert_eq!(
        conflicting_classes(&[old::CATALOG, new::CATALOG]),
        ["ONLY_NAMED"],
        "the same meaning passes; a missing one cannot be compared",
    );
    assert_eq!(
        conflicting_classes(&[old::CATALOG, other::CATALOG, new::CATALOG]),
        ["SAME", "ONLY_NAMED"],
        "each name is reported once",
    );
    assert_eq!(old::CLASSES.len() + new::ALL.len() + other::ALL.len(), 6);
}
