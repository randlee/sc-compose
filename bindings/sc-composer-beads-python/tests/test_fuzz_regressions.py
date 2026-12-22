"""Cross-surface regressions from the Phase T campaign."""
import pytest
import sc_composer_beads as beads


@pytest.mark.parametrize("reference", ["a.b", "", "x" * 33])
@pytest.mark.parametrize("operation", ["attach", "preview_attach"])
def test_fuzz_021_invalid_ref_has_typed_validate_error(tmp_path, reference, operation):
    raised = beads.BeadComposeRequest.create(tmp_path, tmp_path / "f.formula.toml.j2", tmp_path / "f.formula.toml", {}, operation=operation, parent="proj-1", ref=reference)
    assert type(raised) is beads.ScError
    assert raised.code == "BEADS_GRAPH_ID_INVALID"
    assert raised.details["stage"] == "validate"
    assert {key: value for key, value in raised.details.items() if key not in {"rule", "stage"}} == {'field': 'ref', 'value': reference}
    assert isinstance(raised.details["rule"], str)


@pytest.mark.parametrize("endpoint", ["from", "to"])
def test_fuzz_021_invalid_relation_step_has_typed_validate_error(tmp_path, endpoint):
    relation = {"from": "step:build", "to": "bead:proj-1", "type": "blocks"}
    relation[endpoint] = "step:bad.step"
    raised = beads.BeadComposeRequest.create(tmp_path, tmp_path / "f.formula.toml.j2", tmp_path / "f.formula.toml", {}, operation="preview_attach", parent="proj-1", ref="valid", relations=[relation])
    assert type(raised) is beads.ScError
    assert raised.code == "BEADS_GRAPH_ID_INVALID"
    assert raised.details["stage"] == "validate"
    assert {key: value for key, value in raised.details.items() if key not in {"rule", "stage"}} == {'field': 'step', 'value': 'bad.step'}
    assert isinstance(raised.details["rule"], str)


@pytest.mark.parametrize("invalid", ["", " ", "invalid parent", "bad\tparent", "bad\nparent", "bad\rparent"])
@pytest.mark.parametrize("endpoint", ["from", "to"])
@pytest.mark.parametrize("operation", ["attach", "preview_attach"])
def test_invalid_relation_bead_preserves_native_typed_error(tmp_path, invalid, endpoint, operation):
    relation = {"from": "step:build", "to": "bead:proj-1", "type": "blocks"}
    relation[endpoint] = "bead:" + invalid
    raised = beads.BeadComposeRequest.create(
            tmp_path, tmp_path / "template.j2", tmp_path / "output.toml", {},
            operation=operation, parent="proj-1", ref="valid", relations=[relation],
        )
    assert type(raised) is beads.ScError
    assert raised.code == "BEADS_GRAPH_ID_INVALID"
    assert raised.details["stage"] == "validate"
    assert {key: value for key, value in raised.details.items() if key not in {"rule", "stage"}} == {'field': 'bead', 'value': invalid}
    assert isinstance(raised.details["rule"], str)
