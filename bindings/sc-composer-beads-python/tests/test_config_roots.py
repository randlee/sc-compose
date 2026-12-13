from __future__ import annotations

import os
from pathlib import Path

import pytest

import sc_composer_beads as beads


def _write_config(project: Path, text: str) -> None:
    config = project / ".sc" / "sc-compose.toml"
    config.parent.mkdir(parents=True)
    config.write_text(text, encoding="utf-8")


def _set_config_environment(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    home = tmp_path / "home"
    templates = tmp_path / "templates"
    examples = tmp_path / "data" / "examples"
    home.mkdir()
    templates.mkdir()
    examples.mkdir(parents=True)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    monkeypatch.setenv("SC_COMPOSE_TEMPLATE_DIR", str(templates))
    monkeypatch.setenv("SC_COMPOSE_DATA_DIR", str(examples.parent))
    for variable in list(os.environ):
        if variable.startswith("SC_COMPOSE__"):
            monkeypatch.delenv(variable)


def test_request_loads_configured_roots_and_bd_default(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _set_config_environment(tmp_path, monkeypatch)
    project = tmp_path / "project"
    peer = tmp_path / "peer"
    project.mkdir()
    peer.mkdir()
    _write_config(
        project,
        "bd_executable = 'configured-bd'\n[allowed_roots]\npeer = '../peer'\n",
    )

    template = peer / "template.formula.toml.j2"
    template.write_text('title = "{{ value }}"\n', encoding="utf-8")
    output = project / "result.formula.toml"
    request = beads.BeadComposeRequest(project, template, output, {"value": "allowed"})

    assert request.bd_executable == "configured-bd"
    assert beads.render(request).outcome.kind == "succeeded"
    assert output.read_text(encoding="utf-8") == 'title = "allowed"'


def test_explicit_bd_executable_wins_over_configured_default(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _set_config_environment(tmp_path, monkeypatch)
    project = tmp_path / "project"
    project.mkdir()
    _write_config(project, "unexpected = true\nbd_executable = 'configured-bd'\n")
    explicit = tmp_path / "explicit-bd"

    with pytest.warns(UserWarning, match="unexpected"):
        request = beads.BeadComposeRequest(
            project,
            project / "template.formula.toml.j2",
            project / "result.formula.toml",
            {},
            bd_executable=explicit,
        )

    assert request.bd_executable == str(explicit)


def test_template_escape_error_describes_configured_roots(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _set_config_environment(tmp_path, monkeypatch)
    project = tmp_path / "project"
    peer = tmp_path / "peer"
    outside = tmp_path / "outside"
    project.mkdir()
    peer.mkdir()
    outside.mkdir()
    _write_config(project, "[allowed_roots]\npeer = '../peer'\n")
    template = outside / "template.formula.toml.j2"
    template.write_text('title = "outside"\n', encoding="utf-8")
    request = beads.BeadComposeRequest(
        project, template, project / "result.formula.toml", {}
    )

    with pytest.raises(beads.BeadComposeError) as raised:
        beads.render(request)

    assert raised.value.code == "BEADS_TEMPLATE_OUTSIDE_WORKING_DIR"
    assert "Configured roots:" in raised.value.message
    assert "peer:" in raised.value.message
    assert str(peer.resolve()) in raised.value.message
