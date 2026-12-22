"""Configured roots are applied to Python Beads requests."""
from pathlib import Path

import pytest
import sc_composer_beads as beads


def test_home_dropin_allows_beads_peer_include(tmp_path: Path, config_layout, path_of) -> None:
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (root, peer):
        directory.mkdir()
    dropin = config_layout.dropin_dir / "tool.toml"
    dropin.parent.mkdir(parents=True)
    dropin.write_text(f'[allowed_roots]\npeer = "{peer.as_posix()}"\n', encoding="utf-8")
    (peer / "shared.j2").write_text('title = "peer content"\n', encoding="utf-8")
    template = root / "input.formula.toml.j2"
    template.write_text("@<../peer/shared.j2>\n", encoding="utf-8")
    request = beads.BeadComposeRequest.create(root, template, root / "output.formula.toml", {}, operation="render")
    result = beads.render(request)
    assert result.outcome.kind == "succeeded"
    assert "peer content" in path_of(result.rendered_formula).read_text(encoding="utf-8")


def test_load_allowed_roots_returns_provenance_and_warnings(tmp_path: Path, config_layout) -> None:
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (root, peer):
        directory.mkdir()
    config = config_layout.project_config(root)
    config.parent.mkdir()
    config.write_text(
        f'[allowed_roots]\npeer = "{peer.as_posix()}"\nmissing = "absent"\n',
        encoding="utf-8",
    )

    effective = beads.load_allowed_roots(root)

    assert effective.roots == [{
        "name": "peer",
        "path": str(peer.resolve()),
        "source": f"project:{config}",
    }]
    assert [warning["code"] for warning in effective.warnings] == ["WARN_CONFIG_ROOT_MISSING"]
    roots = effective.roots
    roots[0]["path"] = "modified"
    roots.clear()
    warnings = effective.warnings
    warnings[0]["code"] = "modified"
    warnings.clear()
    assert effective.roots[0]["path"] == str(peer.resolve())
    assert effective.warnings[0]["code"] == "WARN_CONFIG_ROOT_MISSING"
    with pytest.raises(AttributeError):
        effective.roots = []
    with pytest.raises(AttributeError):
        effective.warnings = []



def test_relative_root_preserves_path_and_project_source(tmp_path: Path, config_layout) -> None:
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (root, peer):
        directory.mkdir()
    config = config_layout.project_config(root)
    config.parent.mkdir()
    config.write_text("[allowed_roots]\npeer = '../peer'\n", encoding="utf-8")
    result = beads.load_allowed_roots(root)
    peer_root = next(item for item in result.roots if item["name"] == "peer")
    assert peer_root["path"] == str(root / ".." / "peer")
    assert peer_root["source"] == f"project:{config}"
