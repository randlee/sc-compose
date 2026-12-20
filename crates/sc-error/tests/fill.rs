//! `fill` edge-case table.

use sc_error::fill;

mod common;

#[test]
fn fill_edge_case_table() {
    for (template, args, want) in common::FILL_EDGE_CASES {
        assert_eq!(fill(template, args), *want, "template {template:?}");
    }
}

#[test]
fn arguments_use_display() {
    assert_eq!(fill("{a}|{b}|{c}", &[&1.5, &'z', &true]), "1.5|z|true");
}
