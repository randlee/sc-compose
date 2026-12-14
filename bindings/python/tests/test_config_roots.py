"""Configured roots are applied to Python composition requests."""
import os
from pathlib import Path

import sc_compose


def test_home_dropin_allows_peer_include(tmp_path: Path, monkeypatch) -> None:
    home = tmp_path / "home"
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (home, root, peer):
        directory.mkdir()
    dropin = home / ".sc" / "sc-compose.d" / "tool.toml"
    dropin.parent.mkdir(parents=True)
    dropin.write_text(f'[allowed_roots]\npeer = "{peer.as_posix()}"\n', encoding="utf-8")
    (peer / "shared.md").write_text("peer content\n", encoding="utf-8")
    (root / "template.md.j2").write_text("@<../peer/shared.md>\n", encoding="utf-8")
    for key in list(os.environ):
        if key.startswith("SC_COMPOSE__") or key in {"SC_COMPOSE_DATA_DIR", "SC_COMPOSE_TEMPLATE_DIR", "SC_LOG_ROOT"}:
            monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    request = sc_compose.ComposeRequest(root=root, mode=sc_compose.ComposeMode.file("template.md.j2"))
    assert "peer content" in sc_compose.compose(request).rendered_text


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

    effective = sc_compose.load_allowed_roots(root)

    assert effective.roots == [{
        "name": "peer",
        "path": str(peer.resolve()),
        "source": f"project:{config}",
    }]
    assert [warning["code"] for warning in effective.warnings] == ["WARN_CONFIG_ROOT_MISSING"]


def test_escape_error_reports_configured_and_skipped_roots(tmp_path: Path, monkeypatch) -> None:
    import pytest

    home = tmp_path / "home"
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (home, root, peer):
        directory.mkdir()
    config = home / ".sc" / "sc-compose.toml"
    config.parent.mkdir()
    config.write_text(
        f'[allowed_roots]\npeer = "{peer.as_posix()}"\nmissing = "absent"\n',
        encoding="utf-8",
    )
    (root / "template.md.j2").write_text("@<../outside.md>\n", encoding="utf-8")
    for key in list(os.environ):
        if key.startswith("SC_COMPOSE__") or key in {"SC_COMPOSE_DATA_DIR", "SC_COMPOSE_TEMPLATE_DIR", "SC_LOG_ROOT"}:
            monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    with pytest.warns(UserWarning, match="WARN_CONFIG_ROOT_MISSING"):
        request = sc_compose.ComposeRequest(root=root, mode=sc_compose.ComposeMode.file("template.md.j2"))
    with pytest.raises(sc_compose.ScIncludeError) as error:
        sc_compose.compose(request)
    assert error.value.code == "ERR_INCLUDE_ESCAPE"
    assert "peer" in str(error.value) and "missing" in str(error.value)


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
    result = sc_compose.load_allowed_roots(root)
    peer_root = next(item for item in result.roots if item["name"] == "peer")
    assert peer_root["path"] == str(root / ".." / "peer")
    assert peer_root["source"] == f"project:{config}"
