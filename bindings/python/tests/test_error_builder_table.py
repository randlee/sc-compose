"""Returned composition errors and legacy exceptions retain their native facts."""

import errno
import sys
import json
import re
from pathlib import Path

import pytest

import sc_compose
from _errors import expect_error

CATALOG = {
    entry["code"]: entry["hint"]
    for catalog in ["sc-composer.errors.json", "sc-error.errors.json"]
    for entry in json.loads(
        (Path(__file__).resolve().parents[3] / "docs/errors" / catalog).read_text(encoding="utf-8")
    )["errors"]
}


def _missing_template(tmp_path: Path):
    return sc_compose.compose(
        sc_compose.ComposeRequest.create(tmp_path, sc_compose.ComposeMode.file("absent.md.j2"))
    )


def _invalid_variable_name(tmp_path: Path):
    return sc_compose.ComposeRequest.create(
        tmp_path, sc_compose.ComposeMode.file("t.md.j2"), vars_input={"": 1}
    )


def _raised(tmp_path: Path):
    (tmp_path / "r.md.j2").write_text("{{ raise_exception('boom') }}", encoding="utf-8")
    return sc_compose.compose(
        sc_compose.ComposeRequest.create(tmp_path, sc_compose.ComposeMode.file("r.md.j2"))
    )


def _syntax(tmp_path: Path):
    (tmp_path / "s.md.j2").write_text("{{ broken", encoding="utf-8")
    return sc_compose.compose(
        sc_compose.ComposeRequest.create(tmp_path, sc_compose.ComposeMode.file("s.md.j2"))
    )


def _write_to_directory(tmp_path: Path):
    (tmp_path / "w.md.j2").write_text("hello", encoding="utf-8")
    result = sc_compose.compose(
        sc_compose.ComposeRequest.create(tmp_path, sc_compose.ComposeMode.file("w.md.j2"))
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
    return sc_compose.ComposeRequest.create(tmp_path, sc_compose.ComposeMode.file("t.md.j2"), **kwargs)


def _invalid_argument(tmp_path: Path):
    return _request(tmp_path, vars_input={"a": {1, 2}})


def _unknown_mode(tmp_path: Path):
    return sc_compose.ComposePolicy.create(unknown_variable_policy="bogus")


def _extract_format(tmp_path: Path):
    return sc_compose.extract_variables("a", "a", format="bogus")


def _extract_filter(tmp_path: Path):
    return sc_compose.extract_variables("a", "a", include=[1])


def _allowed_roots_string(tmp_path: Path):
    return sc_compose.ComposePolicy.create(allowed_roots="abc")


def _var_file_big_integer(tmp_path: Path):
    path = tmp_path / "big.yaml"
    path.write_text("n: 340282366920938463463374607431768211456\n", encoding="utf-8")
    return sc_compose.load_var_file(path)


ARGUMENT_HINT = "Pass `value` as str, int, float, bool, None, list, tuple or mapping."

# One trigger per code the wheel raises, each with its literal expectation: the exact exception
# class, the code, the hints (attached hints first, then the catalog hint) and the cause text,
# or None when the error has no cause. An errno means an OSError cause with that errno (its text
# differs by platform). The adapter builds the first five itself; the rest are
# composer errors the one builder passes through.
TRIGGERS = [
    (_invalid_argument, sc_compose.ScComposeError, "ERR_ARGUMENT", [ARGUMENT_HINT], None),
    (_invalid_variable_name, sc_compose.ScComposeError, "ERR_ARGUMENT", ["Pass `variable name` as a non-empty name containing only ASCII letters, digits, '.', '_' or '-'."], None),
    (_unknown_mode, sc_compose.ScComposeError, "ERR_ARGUMENT", ["Pass `unknown-variable policy` as one of error, warn, ignore."], None),
    (
        _extract_format,
        sc_compose.ScComposeError,
        "ERR_ARGUMENT",
        ["Pass `extraction format` as one of xml, json, yaml, toml, raw."],
        None,
    ),
    (_extract_filter, sc_compose.ScComposeError, "ERR_ARGUMENT", ["Pass `include` as strings or VariableName instances."], "TypeError: 'int' object is not an instance of 'str'"),
    (_allowed_roots_string, sc_compose.ScComposeError, "ERR_ARGUMENT", ["Pass `allowed_roots` as an iterable of paths or ConfiningRoot instances."], None),
    (
        _missing_template,
        sc_compose.ScResolveError,
        "ERR_RESOLVE_NOT_FOUND",
        ["Check that the path named in the message exists and is readable, or name an existing profile."],
        errno.ENOENT,
    ),
    (
        _raised,
        sc_compose.ScRenderError,
        "ERR_RENDER_RAISED",
        ["Satisfy the condition the template's own message describes, then render again."],
        "invalid operation: boom (in r.md.j2:1)",
    ),
    (
        _syntax,
        sc_compose.ScRenderError,
        "ERR_RENDER_TEMPLATE",
        ["Fix the template at the reported location."],
        "syntax error: unexpected end of input, expected end of variable block (in s.md.j2:1)",
    ),
    (
        _var_file_big_integer,
        sc_compose.ScConfigError,
        "ERR_CONFIG_VARFILE",
        ["Correct the var-file as the message describes."],
        None,
    ),
    (
        _write_to_directory,
        sc_compose.ScRenderError,
        "ERR_RENDER_WRITE",
        ["Use append mode to add to an existing output.", "Check that the destination exists and is writable."],
        errno.EISDIR,
    ),
    (
        _broken_pack,
        sc_compose.ScConfigError,
        "ERR_CONFIG_PARSE",
        ["Fix the syntax of the input. details.path names the file when the input came from one."],
        "EOF while parsing an object at line 1 column 1",
    ),
]

# Codes the adapter builds itself that no wheel call can reach: `err_val_empty` needs an empty
# template body, which the wheel's compose path rejects before the adapter sees it.
UNREACHABLE_FROM_THE_WHEEL = {"ERR_VAL_EMPTY"}


RETURNED_FUNCTION_TRIGGERS = {
    _invalid_argument, _invalid_variable_name, _unknown_mode, _allowed_roots_string,
    _extract_format, _extract_filter, _missing_template, _raised, _syntax,
    _var_file_big_integer, _write_to_directory, _broken_pack,
}
# Keep the original test name and parameter IDs while surfaces migrate independently.
_WINDOWS_OS_ERRORS = {errno.ENOENT: FileNotFoundError, errno.EISDIR: PermissionError}


@pytest.mark.parametrize(("trigger", "exception", "code", "hints", "cause"), TRIGGERS)
def test_wheel_errors_carry_their_class_code_hints_and_cause(
    tmp_path: Path, trigger, exception, code: str, hints: list, cause
) -> None:
    if trigger not in RETURNED_FUNCTION_TRIGGERS:
        with pytest.raises(exception) as caught:
            trigger(tmp_path)
        error = caught.value
        assert type(error) is exception, (type(error), str(error))
        assert error.code == code
        assert error.recovery_hints == hints
        if isinstance(cause, int):
            assert isinstance(error.__cause__, OSError), repr(error.__cause__)
            if sys.platform == "win32":
                assert isinstance(error.__cause__, _WINDOWS_OS_ERRORS[cause]), repr(error.__cause__)
            else:
                assert error.__cause__.errno == cause
        else:
            assert (None if error.__cause__ is None else str(error.__cause__)) == cause
            if cause is not None:
                assert cause not in error.message
        return

    error = expect_error(trigger(tmp_path), code)
    assert type(error) is sc_compose.ScError
    expected_class = {
        sc_compose.ScComposeError: "ARGUMENT", sc_compose.ScResolveError: "RESOLVE",
        sc_compose.ScRenderError: "RENDER", sc_compose.ScConfigError: "CONFIG",
    }[exception]
    document = json.loads(error.to_json())
    assert document == {
        "schema": "sc-error/1", "code": code, "class": expected_class,
        "severity": "error", "message": error.message, "details": error.details,
        "hints": hints, "cause": error.cause,
    }
    assert error.code == code
    assert error.class_name == expected_class
    assert error.severity == "error"
    assert error.hints == hints
    if isinstance(cause, int):
        assert error.cause
        if sys.platform == "win32":
            assert error.cause[0]["kind"] == {
                errno.ENOENT: "NotFound", errno.EISDIR: "PermissionDenied",
            }[cause]
        else:
            assert error.cause[0]["os_error"] == cause
    elif cause is None:
        assert error.cause == []
    else:
        assert error.cause[0]["message"] == cause
        assert cause not in error.message


def test_catalog_hint_is_the_last_hint_of_every_coded_error() -> None:
    for trigger, _, code, hints, _ in TRIGGERS:
        if CATALOG[code]:
            expected = {
                "_invalid_argument": {"name": "value", "expected": "str, int, float, bool, None, list, tuple or mapping"},
                "_invalid_variable_name": {"name": "variable name", "expected": "a non-empty name containing only ASCII letters, digits, '.', '_' or '-'"},
                "_unknown_mode": {"name": "unknown-variable policy", "expected": "one of error, warn, ignore"},
                "_extract_format": {"name": "extraction format", "expected": "one of xml, json, yaml, toml, raw"},
                "_extract_filter": {"name": "include", "expected": "strings or VariableName instances"},
                "_allowed_roots_string": {"name": "allowed_roots", "expected": "an iterable of paths or ConfiningRoot instances"},
            }
            assert hints[-1] == CATALOG[code].format(**expected.get(trigger.__name__, {})), code


def test_every_code_the_adapter_builds_has_a_trigger_or_a_stated_reason() -> None:
    source = "".join(
        path.read_text(encoding="utf-8")
        for path in (Path(__file__).resolve().parents[1] / "src").rglob("*.rs")
    )
    built = {
        match.group(1).upper()
        for match in re.finditer(r"codes::(err_[a-z0-9_]+)\(", source)
    }
    covered = {code for _, _, code, _, _ in TRIGGERS} | UNREACHABLE_FROM_THE_WHEEL
    assert built <= covered, sorted(built - covered)


def test_extract_filter_error_is_the_inner_error_not_a_formatted_copy() -> None:
    error = expect_error(sc_compose.extract_variables("a", "a", include=[1]), "ERR_ARGUMENT")
    assert type(error) is sc_compose.ScError
    assert error.code == "ERR_ARGUMENT"
    assert error.class_name == "ARGUMENT"
    assert error.message == "argument `include` must be strings or VariableName instances; got int"
    assert error.cause == [{"message": "TypeError: 'int' object is not an instance of 'str'"}]
    assert json.loads(error.to_json())["cause"] == error.cause


@pytest.mark.parametrize("field", ["include", "exclude"])
def test_a_string_for_a_name_list_is_an_argument_error(field: str) -> None:
    error = expect_error(sc_compose.extract_variables("a {{ x }}", "a 1", format="raw", **{field: "name"}), "ERR_ARGUMENT")
    assert type(error) is sc_compose.ScError
    assert error.code == "ERR_ARGUMENT"
    assert error.class_name == "ARGUMENT"
    assert json.loads(error.to_json())["details"] == error.details
