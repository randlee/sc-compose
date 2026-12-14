from __future__ import annotations

import os
import stat
from collections.abc import Iterator, Mapping
from pathlib import Path

import pytest

import sc_composer_beads as beads


class _StringMapping(Mapping[str, str]):
    def __init__(self, values: dict[str, str]) -> None:
        self._values = values

    def __getitem__(self, key: str) -> str:
        return self._values[key]

    def __iter__(self) -> Iterator[str]:
        return iter(self._values)

    def __len__(self) -> int:
        return len(self._values)


def _write_fake_bd(root: Path) -> Path:
    active_registry = root / ".beads"
    active_registry.mkdir()
    if os.name == "nt":
        executable = root / "fake-bd.cmd"
        executable.write_text(
            "@echo off\r\n"
            'if /I "%~1"=="where" echo '
            f'{{"path":"{active_registry.as_posix()}"}}\r\n',
            encoding="utf-8",
            newline="",
        )
    else:
        executable = root / "fake-bd"
        executable.write_text(
            "#!/bin/sh\n"
            'if [ "$1" = "where" ]; then '
            f"printf '%s' '{{\"path\":\"{active_registry}\"}}'; "
            "fi\n",
            encoding="utf-8",
        )
        executable.chmod(executable.stat().st_mode | stat.S_IXUSR)
    return executable


def test_request_constructor_accepts_general_string_mapping(tmp_path: Path) -> None:
    variables = _StringMapping({"release": "1.7.0", "channel": "stable"})

    request = beads.BeadComposeRequest(
        tmp_path,
        tmp_path / "template.formula.toml.j2",
        tmp_path / "output.formula.toml",
        {},
        bead_variables=variables,
    )

    assert request.bead_variables == {"channel": "stable", "release": "1.7.0"}


def test_direct_formula_uses_the_same_string_mapping_decoder(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    executable = _write_fake_bd(tmp_path)
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("SC_COMPOSE__BD_EXECUTABLE", str(executable))

    with pytest.raises(beads.BeadComposeError) as raised:
        beads.pour_formula("missing", variables=_StringMapping({"release": "1.7.0"}), dry_run=True)

    assert raised.value.code == "BEADS_DIRECT_SOURCE_FAILED"
