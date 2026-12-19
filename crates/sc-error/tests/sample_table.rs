//! Expansion of `error_codes!` from a small sample table, used as the library would.

use sc_error::{Class, Code, Severity};
use std::collections::HashSet;

mod codes {
    sc_error::error_codes! {
    classes { GRAPH, POUR, }
    DEMO_GRAPH_CYCLE as demo_graph_cycle(node, edge) => GRAPH, Error,
        "graph has a cycle through {node}", "remove the edge {edge}";
    DEMO_POUR_FAILED as demo_pour_failed() => POUR, Error, "pour failed", "";
    DEMO_POUR_DETAIL as demo_pour_detail(detail) => POUR, Error, "{detail}", "see the log";
    DEMO_NOTICE_SKIPPED as demo_notice_skipped(count) => GRAPH, Info,
        "skipped {count} nodes ({count} total)", "";
    DEMO_WARN_BRACES as demo_warn_braces(name) => POUR, Warning,
        "literal {{name}} is {name}", "use {{braces}}";
    DEMO_BAD_PLACEHOLDER as demo_bad_placeholder(a) => POUR, Error, "{a} and {zzz}", "";
    DEMO_PATH_INVALID as demo_path_invalid(path) => POUR, Error, "invalid path {path}", "";
    DEMO_PATH_INVALID_STAGED as demo_path_invalid_staged(path) shares DEMO_PATH_INVALID
        => GRAPH, Warning, "invalid staged path {path}", "restage",
        description = "Variant of DEMO_PATH_INVALID raised while staging.";
    }
}

#[test]
fn all_lists_codes_in_declaration_order() {
    let wires: Vec<&str> = codes::ALL.iter().map(|c| c.wire()).collect();
    assert_eq!(
        wires,
        [
            "DEMO_GRAPH_CYCLE",
            "DEMO_POUR_FAILED",
            "DEMO_POUR_DETAIL",
            "DEMO_NOTICE_SKIPPED",
            "DEMO_WARN_BRACES",
            "DEMO_BAD_PLACEHOLDER",
            "DEMO_PATH_INVALID",
            "DEMO_PATH_INVALID"
        ]
    );
    assert_eq!(codes::ALL[0], codes::DEMO_GRAPH_CYCLE);
    assert_eq!(codes::ALL.len(), 8);
}

#[test]
fn classes_lists_classes_in_declaration_order() {
    assert_eq!(codes::CLASSES, [codes::GRAPH, codes::POUR]);
    assert_eq!(codes::GRAPH.name(), "GRAPH");
    assert_eq!(codes::POUR.to_string(), "POUR");
    assert_ne!(codes::GRAPH, codes::POUR);
}

#[test]
fn rows_carry_declared_data() {
    let code = codes::DEMO_GRAPH_CYCLE;
    assert_eq!(code.wire(), "DEMO_GRAPH_CYCLE");
    assert_eq!(code.class(), codes::GRAPH);
    assert_eq!(code.severity(), Severity::Error);
    assert_eq!(code.message(), "graph has a cycle through {node}");
    assert_eq!(code.hint(), "remove the edge {edge}");
    assert_eq!(code.params(), ["node", "edge"]);
    assert_eq!(codes::DEMO_NOTICE_SKIPPED.severity(), Severity::Info);
    assert_eq!(codes::DEMO_WARN_BRACES.severity(), Severity::Warning);
    assert_eq!(codes::DEMO_POUR_FAILED.params(), [] as [&str; 0]);
    assert_eq!(format!("{code}"), "DEMO_GRAPH_CYCLE");
}

#[test]
fn catalog_matches_all_row_for_row() {
    let catalog = codes::CATALOG;
    assert_eq!(catalog.crate_name, "sc-error");
    assert_eq!(catalog.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(catalog.classes, ["GRAPH", "POUR"]);
    assert_eq!(catalog.errors.len(), codes::ALL.len());
    for (row, code) in catalog.errors.iter().zip(codes::ALL) {
        assert_eq!(row.code, code.wire());
        assert_eq!(row.shares_wire, code.shares_wire());
        assert_eq!(row.class, code.class().name());
        assert_eq!(row.severity, code.severity());
        assert_eq!(row.message, code.message());
        assert_eq!(row.hint, code.hint());
        assert_eq!(row.placeholders, code.params());
        assert!(row.module.ends_with("::codes"), "{}", row.module);
    }
}

#[test]
fn catalog_row_is_full_data_for_one_code() {
    let row = &codes::CATALOG.errors[3];
    assert_eq!(row.code, "DEMO_NOTICE_SKIPPED");
    assert_eq!(row.class, "GRAPH");
    assert_eq!(row.severity.as_str(), "info");
    assert_eq!(row.message, "skipped {count} nodes ({count} total)");
    assert_eq!(row.placeholders, ["count"]);
    assert_eq!(row.hint, "");
}

#[test]
fn wire_strings_are_unique_except_the_declared_variant() {
    let wires: HashSet<&str> = codes::ALL.iter().map(|c| c.wire()).collect();
    assert_eq!(wires.len(), codes::ALL.len() - 1);
    assert!(sc_error::duplicate_wires(&[codes::ALL]).is_empty());
    let codes_set: HashSet<Code> = codes::ALL.iter().copied().collect();
    assert_eq!(
        codes_set.len(),
        codes::ALL.len(),
        "variant rows keep their own identity"
    );
    let classes: HashSet<Class> = codes::CLASSES.iter().copied().collect();
    assert_eq!(classes.len(), 2);
}

#[test]
fn constructors_fill_message_and_hint_by_placeholder_name() {
    let err = codes::demo_graph_cycle("n1", "n1->n2");
    assert_eq!(err.code(), Some(codes::DEMO_GRAPH_CYCLE));
    assert_eq!(err.class(), codes::GRAPH);
    assert_eq!(err.message(), "graph has a cycle through n1");
    assert_eq!(err.hint(), "remove the edge n1->n2");
    assert_eq!(codes::demo_pour_failed().message(), "pour failed");
    assert_eq!(codes::demo_pour_failed().hint(), "");
}

#[test]
fn constructor_accepts_any_display_and_repeats_a_placeholder() {
    let err = codes::demo_notice_skipped(7_u8);
    assert_eq!(err.message(), "skipped 7 nodes (7 total)");
    assert_eq!(err.severity(), Severity::Info);
}

#[test]
fn braces_escape_in_rows() {
    let err = codes::demo_warn_braces("x");
    assert_eq!(err.message(), "literal {name} is x");
    assert_eq!(err.hint(), "use {braces}");
}

#[test]
fn undeclared_placeholder_renders_a_marker_instead_of_panicking() {
    assert_eq!(
        codes::demo_bad_placeholder(1).message(),
        "1 and <missing:zzz>"
    );
}

#[test]
fn from_code_fills_the_detail_placeholder() {
    let err = sc_error::Error::from_code(codes::DEMO_POUR_DETAIL, "free text {not_filled}");
    assert_eq!(err.message(), "free text {not_filled}");
    assert_eq!(err.hint(), "see the log");
    assert_eq!(err.code(), Some(codes::DEMO_POUR_DETAIL));
}

#[test]
fn every_row_renders_without_a_missing_marker_except_the_known_bad_one() {
    for code in codes::ALL {
        let args: Vec<String> = code.params().iter().map(|p| format!("<{p}>")).collect();
        let refs: Vec<&dyn std::fmt::Display> =
            args.iter().map(|a| a as &dyn std::fmt::Display).collect();
        let err = sc_error::Error::new(*code, &refs);
        let known_bad = *code == codes::DEMO_BAD_PLACEHOLDER;
        assert_eq!(err.message().contains("<missing:"), known_bad, "{code}");
        assert!(!err.hint().contains("<missing:"), "{code}");
    }
}

#[test]
fn constructor_name_check_accepts_only_the_lower_cased_wire() {
    let check = sc_error::__private::ctor_matches;
    assert!(check("ERR_A_1", "err_a_1"));
    assert!(!check("ERR_A_1", "err_a_2"));
    assert!(!check("ERR_A", "err_a_1"));
    assert!(!check("ERR_A", "ERR_A"));
    assert!(check("", ""));
}

#[test]
fn shared_wire_variant_has_its_own_class_severity_message_and_catalog_text() {
    let (primary, variant) = (codes::DEMO_PATH_INVALID, codes::DEMO_PATH_INVALID_STAGED);
    assert_eq!(primary.wire(), variant.wire());
    assert_ne!(primary, variant);
    assert!(!primary.shares_wire() && variant.shares_wire());
    let err = codes::demo_path_invalid_staged("p");
    assert_eq!(err.code(), Some(variant));
    assert_eq!(err.class(), codes::GRAPH);
    assert_eq!(err.severity(), Severity::Warning);
    assert_eq!(err.message(), "invalid staged path p");
    assert_eq!(codes::demo_path_invalid("p").class(), codes::POUR);
    let (row, plain) = (&codes::CATALOG.errors[7], &codes::CATALOG.errors[6]);
    assert_eq!(row.code, plain.code);
    assert_eq!(
        row.description,
        "Variant of DEMO_PATH_INVALID raised while staging."
    );
    assert_eq!(plain.description, "");
}

#[test]
fn duplicate_wires_reports_only_undeclared_sharing() {
    let twice = [codes::ALL, codes::ALL];
    let mut bad = sc_error::duplicate_wires(&twice);
    bad.sort_unstable();
    bad.dedup();
    assert_eq!(
        bad.len(),
        codes::ALL.len() - 1,
        "every wire repeats across the two lists"
    );
    let orphan = [codes::DEMO_PATH_INVALID_STAGED];
    assert_eq!(sc_error::duplicate_wires(&[&orphan]), ["DEMO_PATH_INVALID"]);
}

#[test]
fn uncovered_classes_lists_classes_missing_from_a_table() {
    let full = [(codes::GRAPH, 1), (codes::POUR, 2)];
    assert!(sc_error::uncovered_classes(&full, codes::CLASSES).is_empty());
    let partial = [(codes::POUR, "x")];
    assert_eq!(
        sc_error::uncovered_classes(&partial, codes::CLASSES),
        [codes::GRAPH]
    );
    assert_eq!(
        sc_error::uncovered_classes::<u8>(&[], codes::CLASSES).len(),
        2
    );
}
