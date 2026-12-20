use sc_composer_beads::{
    BeadId, GraphConflictReason, GraphDependencyType, GraphFormulaUnsupportedReason, GraphIdField,
    GraphRelationInvalidReason, MissingEdge,
};
use serde_json::json;

#[test]
fn graph_errors_preserve_typed_details_and_recovery() {
    let from = BeadId::new("parent.build").unwrap();
    let to = BeadId::new("parent.test").unwrap();
    let blocks = GraphDependencyType::try_from("blocks".to_owned()).unwrap();
    let related = GraphDependencyType::try_from("related".to_owned()).unwrap();
    let cases = [
        (
            sc_composer_beads::error::graph_parent_not_found(&from),
            json!({"parent":"parent.build"}),
        ),
        (
            sc_composer_beads::error::graph_id_invalid(GraphIdField::Ref, "bad ref"),
            json!({"field":"ref","value":"bad ref"}),
        ),
        (
            sc_composer_beads::error::graph_scope_mismatch(GraphIdField::Parent, "other"),
            json!({"field":"parent","value":"other"}),
        ),
        (
            sc_composer_beads::error::graph_formula_unsupported(
                GraphFormulaUnsupportedReason::VarsDeclared,
            ),
            json!({"reason":"vars_declared"}),
        ),
        (
            sc_composer_beads::error::graph_relation_invalid(
                2,
                GraphRelationInvalidReason::UnknownStep,
            ),
            json!({"index":2,"reason":"unknown_step"}),
        ),
        (
            sc_composer_beads::error::graph_conflict(&from, GraphConflictReason::NotOwned),
            json!({"id":"parent.build","reason":"not_owned"}),
        ),
        (
            sc_composer_beads::error::graph_edge_conflict(sc_composer_beads::error::EdgeConflict {
                from: from.clone(),
                to: to.clone(),
                existing: related,
                requested: blocks.clone(),
            }),
            json!({"from":"parent.build","to":"parent.test","existing":"related","requested":"blocks"}),
        ),
        (
            sc_composer_beads::error::graph_edge_missing(vec![
                MissingEdge {
                    from: from.clone(),
                    to: to.clone(),
                    kind: blocks.clone(),
                },
                MissingEdge {
                    from: to,
                    to: from,
                    kind: blocks,
                },
            ]),
            json!({"edges":[{"from":"parent.build","to":"parent.test","type":"blocks"},{"from":"parent.test","to":"parent.build","type":"blocks"}]}),
        ),
        (
            sc_composer_beads::error::graph_read_failed(sc_composer_beads::error::GraphCommand {
                command: vec!["bd".into(), "show".into(), "parent.build".into()],
                status: Some(7),
                cause: "malformed JSON".into(),
            }),
            json!({"command":["bd","show","parent.build"],"status":7,"cause":"malformed JSON"}),
        ),
        (
            sc_composer_beads::error::graph_apply_failed(sc_composer_beads::error::GraphCommand {
                command: vec!["bd".into(), "create".into(), "--graph".into()],
                status: None,
                cause: "bd rejected the graph".into(),
            }),
            json!({"command":["bd","create","--graph"],"status":null,"cause":"bd rejected the graph"}),
        ),
    ];
    for (error, details) in cases {
        let serialized = serde_json::to_value(sc_composer_beads::ErrorJson(&error)).unwrap();
        assert_eq!(serialized["code"], sc_composer_beads::error_code(&error));
        assert_eq!(serialized["message"], error.to_string());
        assert_eq!(serialized["details"], details);
        assert!(!serialized["recovery"].as_str().unwrap().is_empty());
    }
}

#[test]
fn non_graph_error_preserves_existing_fields_and_adds_context_fields() {
    let error = sc_composer_beads::codes::beads_unknown_schema("future");
    assert_eq!(
        serde_json::to_value(sc_composer_beads::ErrorJson(&error)).unwrap()["code"],
        "BEADS_UNKNOWN_SCHEMA"
    );
    assert!(
        serde_json::to_value(sc_composer_beads::ErrorJson(&error)).unwrap()["message"].is_string()
    );
    assert!(
        serde_json::to_value(sc_composer_beads::ErrorJson(&error)).unwrap()["details"].is_null()
    );
    assert!(
        serde_json::to_value(sc_composer_beads::ErrorJson(&error)).unwrap()["recovery"].is_null()
    );
}

#[test]
fn request_read_errors_preserve_native_sources_and_recovery() {
    for kind in [
        std::io::ErrorKind::NotFound,
        std::io::ErrorKind::PermissionDenied,
        std::io::ErrorKind::InvalidData,
    ] {
        let error = sc_composer_beads::error::request_read_failed(
            "requests/input.json".as_ref(),
            std::io::Error::new(kind, "read diagnostic"),
        );
        let document = serde_json::to_value(sc_composer_beads::ErrorJson(&error)).unwrap();
        assert_eq!(document["code"], "BEADS_REQUEST_READ_FAILED");
        assert_eq!(
            document["details"],
            json!({"path": "requests/input.json", "kind": format!("{kind:?}")})
        );
        let source = std::error::Error::source(&error)
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .unwrap();
        assert_eq!(source.kind(), kind);
    }
}

#[cfg(unix)]
#[test]
fn output_path_invalid_serializes_non_utf8_path_lossily() {
    use std::os::unix::ffi::OsStringExt;
    let path = std::path::PathBuf::from(std::ffi::OsString::from_vec(
        b"out-\xff.formula.toml".to_vec(),
    ));
    let error = sc_composer_beads::error::output_path_invalid(&path, "parent must exist");
    let document =
        serde_json::to_value(sc_composer_beads::ErrorJson(&error)).expect("lossy envelope");
    assert_eq!(document["code"], "BEADS_OUTPUT_PATH_INVALID");
    assert!(
        document["details"]["value"]
            .as_str()
            .unwrap()
            .contains("out-")
    );
}

#[test]
fn unconfirmed_apply_never_promises_nothing_was_written() {
    for ids in [vec![BeadId::new("parent").unwrap()], Vec::new()] {
        let ids_json = serde_json::to_value(&ids).unwrap();
        let error = sc_composer_beads::error::graph_apply_unconfirmed(
            vec!["bd".into(), "create".into(), "--graph".into()],
            "bd create --graph response is missing ids".into(),
            &ids,
        );
        let serialized = serde_json::to_value(sc_composer_beads::ErrorJson(&error)).unwrap();
        assert_eq!(serialized["code"], "BEADS_GRAPH_APPLY_UNCONFIRMED");
        assert_eq!(serialized["message"], error.to_string());
        assert_eq!(
            serialized["details"],
            json!({
                "command": ["bd", "create", "--graph"],
                "cause": "bd create --graph response is missing ids",
                "ids": ids_json,
            })
        );
        let message = serialized["message"].as_str().unwrap();
        let recovery = serialized["recovery"].as_str().unwrap();
        for text in [message, recovery] {
            assert!(!text.contains("nothing was written"), "{text}");
        }
    }
}

#[test]
fn conflict_and_dry_run_recovery_describe_the_actual_operation() {
    let conflict = sc_composer_beads::error::graph_conflict(
        &BeadId::new("parent.step").unwrap(),
        GraphConflictReason::NotOwned,
    );
    serde_json::to_value(sc_composer_beads::ErrorJson(&conflict)).unwrap();
    let preview =
        sc_composer_beads::error::graph_apply_failed(sc_composer_beads::error::GraphCommand {
            command: vec!["bd".into(), "create".into(), "--dry-run".into()],
            status: Some(1),
            cause: "invalid".into(),
        });
    let json = serde_json::to_value(sc_composer_beads::ErrorJson(&preview)).unwrap();
    assert!(!json.to_string().contains("earlier writes"));
}

#[test]
fn error_json_preserves_key_order_and_null_fields() {
    let error = sc_composer_beads::codes::beads_unknown_schema("future");
    assert_eq!(
        serde_json::to_string(&sc_composer_beads::ErrorJson(&error)).unwrap(),
        r#"{"code":"BEADS_UNKNOWN_SCHEMA","message":"unsupported Beads composition schema `future`","details":null,"recovery":null}"#,
    );
}
