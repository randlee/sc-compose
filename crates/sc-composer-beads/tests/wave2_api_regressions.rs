use sc_composer_beads::{BeadComposeError, BeadDiagnostic, BeadRenderBy, GraphIdField};

#[test]
fn library_exposes_all_graph_codes_and_render_mode_parser() {
    assert_eq!(BeadRenderBy::try_from("bd").unwrap(), BeadRenderBy::Bd);
    assert_eq!(
        BeadRenderBy::try_from("sc-compose").unwrap(),
        BeadRenderBy::ScCompose
    );
    assert_eq!(
        BeadRenderBy::try_from("other").unwrap_err(),
        "render_by must be sc-compose or bd"
    );
    for code in [
        BeadComposeError::GRAPH_DIRTY_CODE,
        BeadComposeError::GRAPH_DIRTY_UNKNOWN_CODE,
        BeadComposeError::GRAPH_APPLY_PARTIAL_CODE,
    ] {
        assert!(BeadComposeError::GRAPH_CODES.contains(&code));
    }
}

#[test]
fn canonical_diagnostic_includes_identifier_rule() {
    let error = BeadComposeError::GraphIdInvalid {
        field: GraphIdField::Step,
        value: "bad/id".to_owned(),
    };
    let diagnostic = BeadDiagnostic::from_error(&error);
    assert_eq!(diagnostic.code, "BEADS_GRAPH_ID_INVALID");
    assert_eq!(
        diagnostic.details.unwrap()["rule"],
        GraphIdField::Step.rule()
    );
}

#[test]
fn direct_pour_operand_is_required_by_the_public_type() {
    let input = sc_composer_beads::DirectPourInput {
        operand: "formula".to_owned(),
        working_directory: std::path::PathBuf::from("."),
        variables: Vec::new(),
        operation: sc_composer_beads::BeadOperation::PreviewPour,
        parent: None,
        render_by: BeadRenderBy::Bd,
        strict: false,
        allow_uncommitted: false,
        bd_executable: None,
        allowed_roots: Vec::new(),
    };
    assert_eq!(input.operand, "formula");
}
