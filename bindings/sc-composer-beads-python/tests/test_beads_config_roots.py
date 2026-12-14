"""Configured roots are applied to Python Beads requests."""
import os
from pathlib import Path

import sc_composer_beads as beads


def test_home_dropin_allows_beads_peer_include(tmp_path: Path, monkeypatch) -> None:
    home = tmp_path / "home"
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (home, root, peer):
        directory.mkdir()
    dropin = home / ".sc" / "sc-compose.d" / "tool.toml"
    dropin.parent.mkdir(parents=True)
    dropin.write_text(f'[allowed_roots]\npeer = "{peer.as_posix()}"\n', encoding="utf-8")
    (peer / "shared.j2").write_text('title = "peer content"\n', encoding="utf-8")
    template = root / "input.formula.toml.j2"
    template.write_text("@<../peer/shared.j2>\n", encoding="utf-8")
    for key in list(os.environ):
        if key.startswith("SC_COMPOSE__") or key in {"SC_COMPOSE_DATA_DIR", "SC_COMPOSE_TEMPLATE_DIR", "SC_LOG_ROOT"}:
            monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    request = beads.BeadComposeRequest(root, template, root / "output.formula.toml", {}, operation="render")
    result = beads.render(request)
    assert result.outcome.kind == "succeeded"
    assert "peer content" in Path(result.rendered_formula).read_text(encoding="utf-8")


def test_load_allowed_roots_returns_provenance_and_warnings(tmp_path: Path, monkeypatch) -> None:
    home = tmp_path / "home"
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (home, root, peer):
        directory.mkdir()
    config = root / ".sc" / "sc-compose.toml"
    config.parent.mkdir()
    config.write_text(
        f'[allowed_roots]\npeer = "{peer.as_posix()}"\nmissing = "absent"\n',
        encoding="utf-8",
    )
    for key in list(os.environ):
        if key.startswith("SC_COMPOSE__") or key in {
            "SC_COMPOSE_DATA_DIR", "SC_COMPOSE_TEMPLATE_DIR", "SC_LOG_ROOT"
        }:
            monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))

    effective = beads.load_allowed_roots(root)

    assert effective.roots == [{
        "name": "peer",
        "path": str(peer.resolve()),
        "source": f"project:{config}",
    }]
    assert [warning["code"] for warning in effective.warnings] == ["WARN_CONFIG_ROOT_MISSING"]


def test_relative_root_preserves_path_and_project_source(tmp_path: Path, monkeypatch) -> None:
    home = tmp_path / "home"
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (home, root, peer):
        directory.mkdir()
    config = root / ".sc" / "sc-compose.toml"
    config.parent.mkdir()
    config.write_text("[allowed_roots]\npeer = '../peer'\n", encoding="utf-8")
    for key in list(os.environ):
        if key.startswith("SC_COMPOSE__") or key in {"SC_COMPOSE_DATA_DIR", "SC_COMPOSE_TEMPLATE_DIR", "SC_LOG_ROOT"}:
            monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    result = beads.load_allowed_roots(root)
    peer_root = next(item for item in result.roots if item["name"] == "peer")
    assert peer_root["path"] == str(root / ".." / "peer")
    assert peer_root["source"] == f"project:{config}"
