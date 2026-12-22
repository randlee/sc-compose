//! Catalog metadata is independent of runtime code identity and formatting.

mod documented {
    sc_error::error_codes! {
        classes { GRAPH = "Graph errors.", OTHER }
        GRAPH_CYCLE as graph_cycle(node: "text" = "The node.", edge) => GRAPH, Error,
            "cycle {node}", "remove {edge}", description = "d";
        OTHER_X as other_x(detail: "text" = "What failed.") => OTHER, Error,
            "{detail}", "";
    }
}

#[test]
fn catalog_carries_class_and_placeholder_docs() {
    use sc_error::PlaceholderDoc;
    let catalog = documented::CATALOG;
    assert_eq!(catalog.class_descriptions, ["Graph errors.", ""]);
    assert_eq!(
        catalog.errors[0].placeholders,
        [
            PlaceholderDoc {
                name: "node",
                kind: "text",
                description: "The node."
            },
            PlaceholderDoc {
                name: "edge",
                kind: "",
                description: ""
            },
        ]
    );
    assert_eq!(
        catalog.errors[1].placeholders[0],
        PlaceholderDoc {
            name: "detail",
            kind: "text",
            description: "What failed.",
        }
    );
    assert_eq!(documented::graph_cycle("a", "b").to_string(), "cycle a");
    assert_eq!(documented::other_x("failed").to_string(), "failed");
    assert_eq!(documented::ALL.len(), 2);
}

#[test]
fn placeholder_type_and_description_are_independently_optional() {
    mod partial {
        sc_error::error_codes! {
            classes { INPUT = "" }
            INPUT_X as input_x(typed: "path", described = "A supplied value.", plain)
                => INPUT, Error, "{typed} {described} {plain}", "";
        }
    }
    let docs = partial::CATALOG.errors[0].placeholders;
    assert_eq!(partial::CATALOG.class_descriptions, [""]);
    assert_eq!(docs[0].name, "typed");
    assert_eq!(docs[0].kind, "path");
    assert_eq!(docs[0].description, "");
    assert_eq!(docs[1].name, "described");
    assert_eq!(docs[1].kind, "");
    assert_eq!(docs[1].description, "A supplied value.");
    assert_eq!(docs[2].name, "plain");
    assert_eq!(docs[2].kind, "");
    assert_eq!(docs[2].description, "");
    assert_eq!(partial::input_x("a", "b", "c").to_string(), "a b c");
}

#[test]
fn standard_catalog_is_documented() {
    let catalog = &sc_error::standard::CATALOG;
    assert_eq!(catalog.class_descriptions.len(), 4);
    assert!(
        catalog
            .class_descriptions
            .iter()
            .all(|text| !text.is_empty())
    );
    let mut checked = 0;
    for entry in catalog.errors {
        if !entry.code.params().contains(&"detail") {
            continue;
        }
        let detail = entry
            .placeholders
            .iter()
            .find(|item| item.name == "detail")
            .unwrap();
        assert_eq!(detail.kind, "text", "{}", entry.code.wire());
        assert!(!detail.description.is_empty(), "{}", entry.code.wire());
        checked += 1;
    }
    assert_eq!(checked, 3);
}
