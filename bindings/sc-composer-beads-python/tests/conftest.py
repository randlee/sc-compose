from __future__ import annotations

import os
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

import pytest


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
    monkeypatch.setenv("XDG_CONFIG_HOME", str(home / ".config"))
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
