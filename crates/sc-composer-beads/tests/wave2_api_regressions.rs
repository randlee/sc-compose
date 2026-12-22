use sc_composer_beads::{BeadDiagnostic, BeadRenderBy, GraphIdField};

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
        sc_composer_beads::codes::BEADS_GRAPH_DIRTY,
        sc_composer_beads::codes::BEADS_GRAPH_DIRTY_UNKNOWN,
        sc_composer_beads::codes::BEADS_GRAPH_APPLY_PARTIAL,
    ] {
        assert!(sc_composer_beads::codes::GRAPH_CODES.contains(&code));
    }
}

#[test]
fn canonical_diagnostic_includes_identifier_rule() {
    let error = sc_composer_beads::error::graph_id_invalid(GraphIdField::Step, "bad/id");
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
