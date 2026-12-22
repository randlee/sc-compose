from __future__ import annotations

import json
import os
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

import pytest
import sc_compose

from _cli import cli_run, resolve_sc_compose_cli
from _errors import expect_error


@dataclass(frozen=True)
class ConfigLayout:
    home: Path
    home_config: Path
    dropin_dir: Path

    def project_config(self, root: Path) -> Path:
        return root / ".sc" / "sc-compose.toml"


@pytest.fixture
def isolated_home(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    home = tmp_path / "home"
    home.mkdir()
    for key in list(os.environ):
        if key.startswith("SC_COMPOSE__") or key in {
            "SC_COMPOSE_DATA_DIR",
            "SC_COMPOSE_TEMPLATE_DIR",
            "SC_LOG_ROOT",
        }:
            monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    return home


@pytest.fixture
def config_layout(isolated_home: Path) -> ConfigLayout:
    return ConfigLayout(
        home=isolated_home,
        home_config=isolated_home / ".sc" / "sc-compose.toml",
        dropin_dir=isolated_home / ".sc" / "sc-compose.d",
    )


@pytest.fixture
def path_of() -> Callable[[str | os.PathLike[str]], Path]:
    return Path


@pytest.fixture
def assert_extract_error(sc_compose_cli: Path, tmp_path: Path):
    def check(template: str, rendered: str, format: str, code: str):
        source = tmp_path / "template"
        result = tmp_path / "rendered"
        source.write_text(template, encoding="utf-8")
        result.write_text(rendered, encoding="utf-8")
        cli = cli_run(
            sc_compose_cli,
            "extract",
            str(source),
            str(result),
            "--format",
            format,
            "--json",
        )
        assert cli.returncode == 2, cli.stdout + cli.stderr
        cli_code = json.loads(cli.stdout)["diagnostics"][0]["code"]
        error = expect_error(
            sc_compose.extract_variables(template, rendered, format=format), code
        )
        assert error.code == cli_code == code
        return error

    return check


@pytest.fixture(scope="session")
def sc_compose_cli() -> Path:
    """Build or reuse the CLI once for all wheel-to-CLI parity tests."""
    return resolve_sc_compose_cli()
