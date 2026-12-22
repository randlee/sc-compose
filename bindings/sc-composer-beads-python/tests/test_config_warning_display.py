import os

import sc_composer_beads as beads


def test_config_warnings_are_human_readable(tmp_path, monkeypatch):
    for key in list(os.environ):
        if key.startswith("SC_COMPOSE__") or key in {"SC_COMPOSE_DATA_DIR", "SC_COMPOSE_TEMPLATE_DIR", "SC_LOG_ROOT"}:
            monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("USERPROFILE", str(tmp_path))
    config = tmp_path / ".sc" / "sc-compose.toml"
    config.parent.mkdir()
    config.write_text("unexpected = true\n")
    warnings = beads.load_allowed_roots(tmp_path).warnings
    warning = next(item for item in warnings if item["code"] == "WARN_CONFIG_UNKNOWN_KEY")
    assert "unexpected" in warning["message"]
    assert "UnknownKey" not in warning["message"]
