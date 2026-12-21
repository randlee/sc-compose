"""Every error the wheel raises goes through one builder: code, one message, catalog hints."""

import json
from pathlib import Path

import pytest

import sc_compose

CATALOG = {
    entry["code"]: entry["hint"]
    for entry in json.loads(
        (Path(__file__).resolve().parents[3] / "docs/errors/sc-composer.errors.json").read_text(
            encoding="utf-8"
        )
    )["errors"]
}


def _missing_template(tmp_path: Path):
    return sc_compose.compose(
        sc_compose.ComposeRequest(tmp_path, sc_compose.ComposeMode.file("absent.md.j2"))
    )


def _invalid_variable_name(tmp_path: Path):
    return sc_compose.ComposeRequest(
        tmp_path, sc_compose.ComposeMode.file("t.md.j2"), vars_input={"": 1}
    )


def _raised(tmp_path: Path):
    (tmp_path / "r.md.j2").write_text("{{ raise_exception('boom') }}", encoding="utf-8")
    return sc_compose.compose(
        sc_compose.ComposeRequest(tmp_path, sc_compose.ComposeMode.file("r.md.j2"))
    )


def _syntax(tmp_path: Path):
    (tmp_path / "s.md.j2").write_text("{{ broken", encoding="utf-8")
    return sc_compose.compose(
        sc_compose.ComposeRequest(tmp_path, sc_compose.ComposeMode.file("s.md.j2"))
    )


def _write_to_directory(tmp_path: Path):
    (tmp_path / "w.md.j2").write_text("hello", encoding="utf-8")
    result = sc_compose.compose(
        sc_compose.ComposeRequest(tmp_path, sc_compose.ComposeMode.file("w.md.j2"))
    )
    out = tmp_path / "out"
    out.mkdir()
    return sc_compose.write_composed(result, output=out)


def _broken_pack(tmp_path: Path):
    pack = tmp_path / "broken"
    pack.mkdir()
    (pack / "template.json").write_text("{", encoding="utf-8")
    return sc_compose.get_template("broken", templates_dir=tmp_path)


@pytest.mark.parametrize(
    "trigger",
    [_missing_template, _invalid_variable_name, _raised, _syntax, _write_to_directory, _broken_pack],
)
def test_wheel_errors_carry_code_one_message_and_catalog_hint(tmp_path: Path, trigger) -> None:
    with pytest.raises(Exception) as caught:
        trigger(tmp_path)
    error = caught.value
    assert error.code is not None, error
    cause = error.__cause__
    if cause is not None and str(cause):
        assert str(cause) not in error.message, error.message
    catalog = CATALOG[error.code]
    if catalog:
        assert catalog in error.recovery_hints, (error.code, error.recovery_hints)
