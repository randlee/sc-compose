"""Configured roots are applied to Python composition requests."""
import sys
from pathlib import Path

import sc_compose
from _errors import expect_error


def test_home_dropin_allows_peer_include(tmp_path: Path, config_layout) -> None:
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (root, peer):
        directory.mkdir()
    dropin = config_layout.dropin_dir / "tool.toml"
    dropin.parent.mkdir(parents=True)
    dropin.write_text(f'[allowed_roots]\npeer = "{peer.as_posix()}"\n', encoding="utf-8")
    (peer / "shared.md").write_text("peer content\n", encoding="utf-8")
    (root / "template.md.j2").write_text("@<../peer/shared.md>\n", encoding="utf-8")
    request = sc_compose.ComposeRequest.create(root=root, mode=sc_compose.ComposeMode.file("template.md.j2"))
    assert "peer content" in sc_compose.compose(request).rendered_text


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
    effective = sc_compose.load_allowed_roots(root)

    assert effective.roots == [{
        "name": "peer",
        "path": str(peer.resolve()),
        "source": f"project:{config}",
    }]
    assert [warning["code"] for warning in effective.warnings] == ["WARN_CONFIG_ROOT_MISSING"]


def test_escape_error_reports_configured_and_skipped_roots(tmp_path: Path, config_layout) -> None:
    import pytest

    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (root, peer):
        directory.mkdir()
    config = config_layout.home_config
    config.parent.mkdir()
    config.write_text(
        f'[allowed_roots]\npeer = "{peer.as_posix()}"\nmissing = "absent"\n',
        encoding="utf-8",
    )
    (tmp_path / "outside.md").write_text("secret", encoding="utf-8")
    (root / "template.md.j2").write_text("@<../outside.md>\n", encoding="utf-8")
    with pytest.warns(UserWarning, match="WARN_CONFIG_ROOT_MISSING"):
        request = sc_compose.ComposeRequest.create(root=root, mode=sc_compose.ComposeMode.file("template.md.j2"))
    error = expect_error(sc_compose.compose(request), "ERR_INCLUDE_ESCAPE")
    assert type(error) is sc_compose.ScError
    assert error.code == "ERR_INCLUDE_ESCAPE"
    # A verbatim Windows root resolves `..` when the include is joined to it.
    escaped = root.parent / "outside.md" if sys.platform == "win32" else root / ".." / "outside.md"
    assert error.message == f"include path escapes confinement root: {escaped}"
    assert "Allowed roots" not in error.message
    assert error.hints == [
        "Keep the include inside a configured root, or add its directory as an allowed root."
    ]


def test_relative_root_preserves_path_and_project_source(tmp_path: Path, config_layout) -> None:
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (root, peer):
        directory.mkdir()
    config = config_layout.project_config(root)
    config.parent.mkdir()
    config.write_text("[allowed_roots]\npeer = '../peer'\n", encoding="utf-8")
    result = sc_compose.load_allowed_roots(root)
    peer_root = next(item for item in result.roots if item["name"] == "peer")
    assert peer_root["path"] == str(root / ".." / "peer")
    assert peer_root["source"] == f"project:{config}"
