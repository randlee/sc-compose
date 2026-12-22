"""Smoke rendering uses configured confinement metadata at the shared producer."""
from pathlib import Path

import pytest
import sc_compose
from _errors import expect_error


def test_smoke_escape_under_a_skipped_root(
    tmp_path: Path, isolated_home: Path
) -> None:
    root = tmp_path / "workspace"
    (root / ".sc").mkdir(parents=True)
    (tmp_path / "blocked.j2").write_text("secret", encoding="utf-8")
    (root / "fixture.j2").write_text("@<../blocked.j2>\n", encoding="utf-8")
    (root / "vars.json").write_text("{}", encoding="utf-8")
    (root / ".sc/sc-compose.toml").write_text(
        "[allowed_roots]\nblocked = 'missing'\n", encoding="utf-8"
    )
    with pytest.warns(UserWarning, match="root blocked does not exist"):
        raised = expect_error(sc_compose.reports_smoke(root, fixture="fixture.j2", vars="vars.json"), "ERR_INCLUDE_ESCAPE")
    assert raised.code == "ERR_INCLUDE_ESCAPE"
    assert raised.class_name == "INCLUDE"
    assert "Allowed roots" not in raised.message
    assert raised.hints
