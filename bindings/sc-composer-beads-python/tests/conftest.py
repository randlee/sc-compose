from __future__ import annotations

import os
from pathlib import Path

import pytest


@pytest.fixture(autouse=True)
def isolate_user_and_beads_environment(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Keep every wheel test's user configuration and Beads state private."""
    for name in tuple(os.environ):
        if name.startswith(("XDG_", "BEADS_", "BD_DOLT_")):
            monkeypatch.delenv(name, raising=False)

    home = tmp_path / ".isolated-home"
    directories = {
        "HOME": home,
        "USERPROFILE": home,
        "APPDATA": home / "AppData" / "Roaming",
        "XDG_CONFIG_HOME": home / ".config",
        "XDG_CACHE_HOME": home / ".cache",
        "XDG_DATA_HOME": home / ".local" / "share",
        "XDG_STATE_HOME": home / ".local" / "state",
        "XDG_RUNTIME_DIR": tmp_path / "runtime",
        "XDG_CONFIG_DIRS": tmp_path / "xdg-config-dirs",
        "XDG_DATA_DIRS": tmp_path / "xdg-data-dirs",
        "BEADS_DIR": tmp_path / ".beads",
    }
    for name, directory in directories.items():
        directory.mkdir(parents=True, exist_ok=True)
        monkeypatch.setenv(name, str(directory))
    directories["XDG_RUNTIME_DIR"].chmod(0o700)

    monkeypatch.setenv("BEADS_NO_DAEMON", "1")
    monkeypatch.setenv("BD_DOLT_AUTO_PUSH", "false")
    monkeypatch.setenv("BD_DOLT_LOCAL_ONLY", "true")
