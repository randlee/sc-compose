//! Checks for the declared composer code table.

#[test]
fn every_composer_row_renders_without_missing_markers() {
    for row in crate::codes::CATALOG.errors {
        let values: Vec<&dyn std::fmt::Display> = row
            .code
            .params()
            .iter()
            .map(|name| name as &dyn std::fmt::Display)
            .collect();
        assert!(
            !sc_error::fill(row.code.message(), &values).contains("<missing:"),
            "{}",
            row.code.wire()
        );
        assert!(
            !sc_error::fill(row.code.hint(), &values).contains("<missing:"),
            "{}",
            row.code.wire()
        );
    }
    let pairs: Vec<_> = crate::codes::CLASSES
        .iter()
        .copied()
        .map(|class| (class, ()))
        .collect();
    let classes: Vec<_> = crate::codes::ALL.iter().map(|code| code.class()).collect();
    assert!(sc_error::uncovered_classes(&pairs, &classes).is_empty());
    assert!(sc_error::duplicate_wires(&[crate::codes::ALL]).is_empty());
}

#[test]
fn composer_rows_match_v190_wire_and_class() {
    #[derive(Debug)]
    enum V190Class {
        Resolve,
        Include,
        Validation,
        Render,
        Config,
        Extract,
        Notice,
    }
    use V190Class::*;
    let rows: &[(&str, V190Class, i32, Option<&str>)] =
        include!("../tests/data/error_class_v190.in");
    let excluded = [
        "WARN_CONFIG_FILE_UNPARSABLE",
        "WARN_CONFIG_FILE_UNREADABLE",
        "WARN_CONFIG_UNKNOWN_KEY",
        "WARN_CONFIG_ROOT_MISSING",
        "WARN_CONFIG_ROOT_NOT_FOLDER",
        "WARN_CONFIG_INVALID_VALUE",
    ];
    let expected: Vec<_> = rows
        .iter()
        .filter(|(wire, _, _, _)| !excluded.contains(wire))
        .map(|(wire, class, _, _)| (*wire, format!("{class:?}").to_uppercase()))
        .collect();
    let actual: Vec<_> = crate::codes::ALL
        .iter()
        .map(|code| (code.wire(), code.class().name().to_owned()))
        .collect();
    assert_eq!(actual, expected);
}
