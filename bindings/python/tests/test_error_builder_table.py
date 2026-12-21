"""Every error the wheel raises goes through one builder: exact code, one message, catalog hints."""

import json
import re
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


def _request(tmp_path: Path, **kwargs):
    return sc_compose.ComposeRequest(tmp_path, sc_compose.ComposeMode.file("t.md.j2"), **kwargs)


def _invalid_argument(tmp_path: Path):
    return _request(tmp_path, vars_input={"a": {1, 2}})


def _unknown_mode(tmp_path: Path):
    return sc_compose.ComposePolicy(unknown_variable_policy="bogus")


def _extract_format(tmp_path: Path):
    return sc_compose.extract_variables("a", "a", format="bogus")


def _extract_filter(tmp_path: Path):
    return sc_compose.extract_variables("a", "a", include=[1])


def _var_file_big_integer(tmp_path: Path):
    path = tmp_path / "big.yaml"
    path.write_text("n: 340282366920938463463374607431768211456\n", encoding="utf-8")
    return sc_compose.load_var_file(path)


# One trigger per code the wheel raises. The adapter itself builds the first six; the rest are
# composer errors the one builder passes through.
TRIGGERS = [
    (_invalid_argument, "ERR_VAL_OBJECT_SHAPE"),
    (_invalid_variable_name, "ERR_CONFIG_PARSE"),
    (_unknown_mode, "ERR_CONFIG_MODE"),
    (_extract_format, "ERR_EXTRACT_FORMAT_UNSUPPORTED"),
    (_extract_filter, "ERR_EXTRACT_INVALID_REQUEST"),
    (_missing_template, "ERR_RESOLVE_NOT_FOUND"),
    (_raised, "ERR_RENDER_RAISED"),
    (_syntax, "ERR_RENDER_TEMPLATE"),
    (_var_file_big_integer, "ERR_CONFIG_VARFILE"),
    (_write_to_directory, "ERR_RENDER_WRITE"),
    (_broken_pack, "ERR_CONFIG_PARSE"),
]

# Codes the adapter builds itself that no wheel call can reach: `err_val_empty` needs an empty
# template body, which the wheel's compose path rejects before the adapter sees it.
UNREACHABLE_FROM_THE_WHEEL = {"ERR_VAL_EMPTY"}


@pytest.mark.parametrize(("trigger", "expected"), TRIGGERS)
def test_wheel_errors_carry_their_code_one_message_and_catalog_hint(
    tmp_path: Path, trigger, expected: str
) -> None:
    with pytest.raises(Exception) as caught:
        trigger(tmp_path)
    error = caught.value
    assert error.code == expected, (error.code, str(error))
    cause = error.__cause__
    if cause is not None and str(cause):
        assert str(cause) not in error.message, error.message
    catalog = CATALOG[expected]
    attached = [hint for hint in error.recovery_hints if hint != catalog]
    assert error.recovery_hints == attached + ([catalog] if catalog else [])


def test_every_code_the_adapter_builds_has_a_trigger_or_a_stated_reason() -> None:
    source = "".join(
        path.read_text(encoding="utf-8")
        for path in (Path(__file__).resolve().parents[1] / "src").rglob("*.rs")
    )
    built = {
        match.group(1).upper()
        for match in re.finditer(r"codes::(err_[a-z0-9_]+)\(", source)
    }
    covered = {code for _, code in TRIGGERS} | UNREACHABLE_FROM_THE_WHEEL
    assert built <= covered, sorted(built - covered)
