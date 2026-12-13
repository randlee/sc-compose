from pathlib import Path

import pytest

import sc_composer_beads as beads


@pytest.mark.parametrize("outside_template", [True, False])
def test_refused_read_reports_all_effective_roots(tmp_path: Path, outside_template: bool):
    project = tmp_path / "project"
    configured = tmp_path / "configured"
    explicit = tmp_path / "explicit"
    outside = tmp_path / "outside"
    for path in (project, configured, explicit, outside):
        path.mkdir()
    config = project / ".sc" / "sc-compose.toml"
    config.parent.mkdir()
    config.write_text("[allowed_roots]\npeer = '../configured'\n", encoding="utf-8")
    blocked = outside / "outside.formula.toml.j2"
    blocked.write_text("value = 1\n", encoding="utf-8")
    inside = project / "inside.formula.toml.j2"
    inside.write_text("@<../outside/outside.formula.toml.j2>\n", encoding="utf-8")
    request = beads.BeadComposeRequest(
        project, blocked if outside_template else inside, project / "out.formula.toml", {},
        allowed_roots=[explicit],
    )
    if outside_template:
        with pytest.raises(beads.BeadComposeError) as raised:
            beads.render(request)
        assert raised.value.code == "BEADS_TEMPLATE_OUTSIDE_WORKING_DIR"
        message = raised.value.message
    else:
        receipt = beads.render(request)
        assert receipt.outcome.kind == "failed"
        assert receipt.outcome.code == "BEADS_RENDER_FAILED"
        message = receipt.stages[0].stderr_excerpt
    for root in (project, configured, explicit):
        assert str(root.resolve()) in message
