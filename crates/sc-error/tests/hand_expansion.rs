//! The worked example in DESIGN.md: the macro output equals the hand-written expansion.

mod generated {
    sc_error::error_codes! {
        classes { GRAPH }
        BEADS_GRAPH_CYCLE as beads_graph_cycle(node, edge) => GRAPH, Error,
            "graph has a cycle through {node}", "remove the edge {edge}";
    }
}

/// Hand-written copy of the expansion shown in DESIGN.md (doc attributes omitted).
mod by_hand {
    pub mod codes {
        pub const GRAPH: sc_error::Class = {
            static ROW: sc_error::ClassRow = sc_error::ClassRow { name: "GRAPH" };
            sc_error::Class::new(&ROW)
        };
        pub const BEADS_GRAPH_CYCLE: sc_error::Code = {
            static ROW: sc_error::CodeRow = sc_error::CodeRow {
                wire: "BEADS_GRAPH_CYCLE",
                class: GRAPH,
                severity: sc_error::Severity::Error,
                message: "graph has a cycle through {node}",
                hint: "remove the edge {edge}",
                params: &["node", "edge"],
            };
            sc_error::Code::new(&ROW)
        };
        const _: () = assert!(
            sc_error::__private::ctor_matches("BEADS_GRAPH_CYCLE", "beads_graph_cycle"),
            "constructor name must be the lower-cased code name",
        );
        pub fn beads_graph_cycle(
            node: impl ::core::fmt::Display,
            edge: impl ::core::fmt::Display,
        ) -> sc_error::Error {
            sc_error::Error::new(
                BEADS_GRAPH_CYCLE,
                &[
                    &node as &dyn ::core::fmt::Display,
                    &edge as &dyn ::core::fmt::Display,
                ],
            )
        }
        pub const ALL: &[sc_error::Code] = &[BEADS_GRAPH_CYCLE];
        pub const CLASSES: &[sc_error::Class] = &[GRAPH];
        pub const CATALOG: sc_error::Catalog = sc_error::Catalog {
            crate_name: env!("CARGO_PKG_NAME"),
            version: env!("CARGO_PKG_VERSION"),
            classes: &["GRAPH"],
            errors: &[sc_error::CatalogRow {
                code: "BEADS_GRAPH_CYCLE",
                module: module_path!(),
                class: "GRAPH",
                severity: sc_error::Severity::Error,
                message: "graph has a cycle through {node}",
                placeholders: &["node", "edge"],
                hint: "remove the edge {edge}",
            }],
        };
    }
}

#[test]
fn macro_output_has_the_same_data_and_behaviour_as_the_hand_expansion() {
    let (made, hand) = (&generated::codes::ALL[0], &by_hand::codes::ALL[0]);
    assert_eq!(by_hand::codes::CLASSES, [by_hand::codes::GRAPH]);
    assert_eq!(generated::codes::CLASSES.len(), 1);
    assert_eq!(made.wire(), hand.wire());
    assert_eq!(made.class().name(), hand.class().name());
    assert_eq!(made.severity(), hand.severity());
    assert_eq!(made.message(), hand.message());
    assert_eq!(made.hint(), hand.hint());
    assert_eq!(made.params(), hand.params());
    let (a, b) = (
        generated::codes::beads_graph_cycle("n", "e"),
        by_hand::codes::beads_graph_cycle("n", "e"),
    );
    assert_eq!(a.message(), b.message());
    assert_eq!(a.hint(), b.hint());
    assert_eq!(a.message(), "graph has a cycle through n");
}

#[test]
fn catalog_differs_only_in_the_module_path() {
    let (made, hand) = (generated::codes::CATALOG, by_hand::codes::CATALOG);
    assert_eq!(made.crate_name, hand.crate_name);
    assert_eq!(made.classes, hand.classes);
    assert_eq!(made.errors.len(), 1);
    let (m, h) = (made.errors[0], hand.errors[0]);
    assert_eq!(
        (
            m.code,
            m.class,
            m.severity,
            m.message,
            m.placeholders,
            m.hint
        ),
        (
            h.code,
            h.class,
            h.severity,
            h.message,
            h.placeholders,
            h.hint
        )
    );
    assert!(m.module.ends_with("generated::codes"), "{}", m.module);
    assert!(h.module.ends_with("by_hand::codes"), "{}", h.module);
}
