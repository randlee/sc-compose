//! Pointer-identity equality and hashing of `Class` and `Code`.

use sc_error::{Class, ClassRow, Code, CodeRow, Severity};
use std::collections::HashMap;

static ROW_A: ClassRow = ClassRow { name: "SAME" };
static ROW_B: ClassRow = ClassRow { name: "SAME" };
static CODE_A: CodeRow = CodeRow {
    wire: "SAME_CODE",
    class: Class::new(&ROW_A),
    severity: Severity::Error,
    message: "m",
    hint: "",
    params: &[],
    details: &[],
    shares_wire: false,
};
static CODE_B: CodeRow = CodeRow {
    wire: "SAME_CODE",
    class: Class::new(&ROW_A),
    severity: Severity::Error,
    message: "m",
    hint: "",
    params: &[],
    details: &[],
    shares_wire: false,
};
const CLASS_CONST: Class = Class::new(&ROW_A);
const CODE_CONST: Code = Code::new(&CODE_A);

#[test]
fn copies_of_a_class_are_equal() {
    let first = Class::new(&ROW_A);
    let copy = first;
    assert_eq!(first, copy);
    assert_eq!(first, CLASS_CONST);
    assert_eq!(CLASS_CONST, CLASS_CONST);
}

#[test]
fn classes_with_the_same_name_but_different_rows_differ() {
    assert_ne!(Class::new(&ROW_A), Class::new(&ROW_B));
    assert_eq!(Class::new(&ROW_A).name(), Class::new(&ROW_B).name());
}

#[test]
fn copies_of_a_code_are_equal_and_distinct_rows_differ() {
    assert_eq!(Code::new(&CODE_A), CODE_CONST);
    assert_ne!(Code::new(&CODE_A), Code::new(&CODE_B));
    assert_eq!(Code::new(&CODE_A).wire(), Code::new(&CODE_B).wire());
}

#[test]
fn hash_follows_identity() {
    let mut classes = HashMap::new();
    classes.insert(Class::new(&ROW_A), 1);
    classes.insert(Class::new(&ROW_B), 2);
    classes.insert(CLASS_CONST, 3);
    assert_eq!(classes.len(), 2);
    assert_eq!(classes[&Class::new(&ROW_A)], 3);

    let mut codes = HashMap::new();
    codes.insert(Code::new(&CODE_A), "a");
    codes.insert(Code::new(&CODE_B), "b");
    codes.insert(CODE_CONST, "c");
    assert_eq!(codes.len(), 2);
    assert_eq!(codes[&Code::new(&CODE_A)], "c");
}

#[test]
fn debug_and_display_name_the_row() {
    assert_eq!(format!("{CLASS_CONST:?}"), "Class(SAME)");
    assert_eq!(CLASS_CONST.to_string(), "SAME");
    assert_eq!(format!("{CODE_CONST:?}"), "Code(SAME_CODE)");
    assert_eq!(CODE_CONST.to_string(), "SAME_CODE");
}

#[test]
fn severity_spellings() {
    assert_eq!(Severity::Error.as_str(), "error");
    assert_eq!(Severity::Warning.to_string(), "warning");
    assert_eq!(Severity::Info.as_str(), "info");
}

#[test]
fn duplicate_wires_flags_undeclared_repeats_for_hand_built_rows() {
    let (a, b) = (Code::new(&CODE_A), Code::new(&CODE_B));
    assert_eq!(sc_error::duplicate_wires(&[&[a, b]]), ["SAME_CODE"]);
    assert_eq!(sc_error::duplicate_wires(&[&[a], &[b]]), ["SAME_CODE"]);
    assert!(sc_error::duplicate_wires(&[&[a]]).is_empty());
}
