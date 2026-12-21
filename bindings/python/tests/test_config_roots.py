"""Configured roots are applied to Python composition requests."""
from pathlib import Path

import sc_compose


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
    request = sc_compose.ComposeRequest(root=root, mode=sc_compose.ComposeMode.file("template.md.j2"))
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
        request = sc_compose.ComposeRequest(root=root, mode=sc_compose.ComposeMode.file("template.md.j2"))
    with pytest.raises(sc_compose.ScIncludeError) as error:
        sc_compose.compose(request)
    assert error.value.code == "ERR_INCLUDE_ESCAPE"
    # Full roots/skipped-root document assertions exercise the same adapter copy in
    # config::tests::settings_copy_preserves_roots_in_the_escape_document until .8.
    assert error.value.message == f"include path escapes confinement root: {root / '..' / 'outside.md'}"
    assert "Allowed roots" not in error.value.message
    assert error.value.recovery_hints == [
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
