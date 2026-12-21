//! The macro output equals the hand-written expansion of a worked example row.

mod generated {
    sc_error::error_codes! {
        classes { GRAPH = "Graph rows." }
        GRAPH_CYCLE as graph_cycle(node: "text" = "The graph node.", edge) => GRAPH, Error,
            "graph has a cycle through {node}", "remove the edge {edge}",
            description = "Raised when the pour graph contains a cycle.";
    }
}

/// Hand-written copy of the macro expansion (doc attributes omitted).
mod by_hand {
    pub const GRAPH: sc_error::Class = {
        static ROW: sc_error::ClassRow = sc_error::ClassRow { name: "GRAPH" };
        sc_error::Class::new(&ROW)
    };
    pub const GRAPH_CYCLE: sc_error::Code = {
        static ROW: sc_error::CodeRow = sc_error::CodeRow {
            wire: "GRAPH_CYCLE",
            class: GRAPH,
            severity: sc_error::Severity::Error,
            message: "graph has a cycle through {node}",
            hint: "remove the edge {edge}",
            params: &["node", "edge"],
            details: &[],
            shares_wire: false,
        };
        sc_error::Code::new(&ROW)
    };
    const _: () = assert!(
        sc_error::__private::ctor_matches("GRAPH_CYCLE", "graph_cycle"),
        "constructor name must be the lower-cased code name",
    );
    const _: () = assert!(
        sc_error::__private::class_declared(GRAPH, CLASSES),
        "row class must be declared in this call's classes block",
    );
    pub fn graph_cycle(
        node: impl ::core::fmt::Display,
        edge: impl ::core::fmt::Display,
    ) -> sc_error::Error {
        sc_error::Error::new(
            GRAPH_CYCLE,
            &[
                &node as &dyn ::core::fmt::Display,
                &edge as &dyn ::core::fmt::Display,
            ],
        )
    }
    pub const ALL: &[sc_error::Code] = &[GRAPH_CYCLE];
    pub const CLASSES: &[sc_error::Class] = &[GRAPH];
    pub const CATALOG: sc_error::Catalog = sc_error::Catalog {
        crate_name: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
        classes: CLASSES,
        class_descriptions: &["Graph rows."],
        errors: &[sc_error::CatalogEntry {
            code: GRAPH_CYCLE,
            module: module_path!(),
            description: "Raised when the pour graph contains a cycle.",
            placeholders: &[
                sc_error::PlaceholderDoc {
                    name: "node",
                    kind: "text",
                    description: "The graph node.",
                },
                sc_error::PlaceholderDoc {
                    name: "edge",
                    kind: "",
                    description: "",
                },
            ],
        }],
    };
}

#[test]
fn macro_output_has_the_same_data_and_behaviour_as_the_hand_expansion() {
    let (made, hand) = (&generated::ALL[0], &by_hand::ALL[0]);
    assert_eq!(by_hand::CLASSES, [by_hand::GRAPH]);
    assert_eq!(generated::CLASSES.len(), 1);
    assert_eq!(made.wire(), hand.wire());
    assert_eq!(made.class().name(), hand.class().name());
    assert_eq!(made.severity(), hand.severity());
    assert_eq!(made.message(), hand.message());
    assert_eq!(made.hint(), hand.hint());
    assert_eq!(made.params(), hand.params());
    let (a, b) = (
        generated::graph_cycle("n", "e"),
        by_hand::graph_cycle("n", "e"),
    );
    assert_eq!(a.message(), b.message());
    assert_eq!(
        a.fields().hints.pop().unwrap_or_default(),
        b.fields().hints.pop().unwrap_or_default()
    );
    assert_eq!(a.message(), "graph has a cycle through n");
}

#[test]
fn catalog_differs_only_in_the_module_path() {
    let (made, hand) = (generated::CATALOG, by_hand::CATALOG);
    assert_eq!(made.crate_name, hand.crate_name);
    assert_eq!(made.class_descriptions, hand.class_descriptions);
    assert_eq!(
        made.classes
            .iter()
            .map(|class| class.name())
            .collect::<Vec<_>>(),
        hand.classes
            .iter()
            .map(|class| class.name())
            .collect::<Vec<_>>()
    );
    assert_eq!(made.errors.len(), 1);
    let (m, h) = (made.errors[0], hand.errors[0]);
    assert_eq!(m.code.wire(), h.code.wire());
    assert_eq!(m.code.class().name(), h.code.class().name());
    assert_eq!(m.code.severity(), h.code.severity());
    assert_eq!(m.code.message(), h.code.message());
    assert_eq!(m.code.params(), h.code.params());
    assert_eq!(m.code.hint(), h.code.hint());
    assert_eq!(m.code.shares_wire(), h.code.shares_wire());
    assert_eq!(m.description, h.description);
    assert_eq!(m.placeholders, h.placeholders);
    assert!(m.module.ends_with("::generated"), "{}", m.module);
    assert!(h.module.ends_with("by_hand"), "{}", h.module);
}
