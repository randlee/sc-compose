"""Keep the package export surface stable when reusing native exports."""

import sc_composer_beads as beads


def test_public_exports_keep_their_names_and_order() -> None:
    expected = [
        "BEADS_SCHEMA_V1",
        "BEADS_GRAPH_DIRTY",
        "BEADS_GRAPH_DIRTY_UNKNOWN",
        "BEADS_GRAPH_APPLY_PARTIAL",
        "BEADS_GRAPH_APPLY_FAILED",
        "BEADS_GRAPH_APPLY_UNCONFIRMED",
        "BEADS_GRAPH_CONFLICT",
        "BEADS_GRAPH_EDGE_CONFLICT",
        "BEADS_GRAPH_EDGE_MISSING",
        "BEADS_GRAPH_FORMULA_UNSUPPORTED",
        "BEADS_GRAPH_ID_INVALID",
        "BEADS_GRAPH_PARENT_NOT_FOUND",
        "BEADS_GRAPH_READ_FAILED",
        "BEADS_GRAPH_RELATION_INVALID",
        "BEADS_GRAPH_SCOPE_MISMATCH",
        "BeadComposeError",
        "BeadComposeReceipt",
        "BeadComposeRequest",
        "BeadOperation",
        "BeadOutcome",
        "BeadStage",
        "BeadStageOutcome",
        "BeadStageReceipt",
        "EffectiveRoots",
        "PourAuthorization",
        "execute",
        "load_allowed_roots",
        "pour",
        "attach",
        "preview_attach",
        "repour",
        "preview_pour",
        "preview_repour",
        "pour_formula",
        "render",
        "validate",
    ]
    assert beads.__all__ == expected
    assert {name for name in vars(beads) if not name.startswith("_")} == set(expected)
    assert all(getattr(beads, name) is not None for name in expected)
