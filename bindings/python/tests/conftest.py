"""Keep implicit configuration reads independent of the developer's machine."""

import os

import pytest


@pytest.fixture(autouse=True)
def isolated_config_environment(tmp_path_factory, monkeypatch):
    root = tmp_path_factory.mktemp("config-environment")
    for name in list(os.environ):
        if name.startswith("SC_COMPOSE__") or name in (
            "SC_COMPOSE_TEMPLATE_DIR", "SC_COMPOSE_DATA_DIR", "SC_LOG_ROOT"
        ):
            monkeypatch.delenv(name)
    for name in ["home", "templates", "data/examples"]:
        (root / name).mkdir(parents=True)
    monkeypatch.setenv("HOME", str(root / "home"))
    monkeypatch.setenv("USERPROFILE", str(root / "home"))
    monkeypatch.setenv("SC_COMPOSE_TEMPLATE_DIR", str(root / "templates"))
    monkeypatch.setenv("SC_COMPOSE_DATA_DIR", str(root / "data"))
