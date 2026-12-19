"""Keep the package export surface stable when reusing native exports."""

import sc_composer_beads as beads
from sc_composer_beads import _native


def test_public_exports_keep_their_names_and_tail_order() -> None:
    expected = [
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
    graph_names = {name for name in dir(_native) if name.startswith("BEADS_GRAPH_")}
    assert beads.__all__[0] == "BEADS_SCHEMA_V1"
    assert set(beads.__all__[1 : 1 + len(graph_names)]) == graph_names
    assert beads.__all__[1 + len(graph_names) :] == expected
    assert {name for name in vars(beads) if not name.startswith("_")} == set(beads.__all__)
    assert all(getattr(beads, name) is not None for name in beads.__all__)
