"""Wheel and CLI expose the same complete shared error documents."""
import errno
import json
import os
import re
import sys
from pathlib import Path

import pytest
import sc_compose
from _cli import cli_run
from _errors import assert_document, canonical, expect_error


@pytest.mark.parametrize(
    "case",
    ["extract_format", "render_missing", "render_required", "validate_frontmatter", "include_escape", "resolve_missing"],
)
def test_cli_and_wheel_document_equal(case: str, tmp_path: Path, sc_compose_cli: Path) -> None:
    root = tmp_path.resolve()
    mode = sc_compose.ComposeMode.file("template.j2")
    if case == "extract_format":
        template, rendered = root / "source", root / "rendered"
        source_text = '{"name": "{{ name }}"}'
        template.write_text(source_text, encoding="utf-8")
        rendered.write_text("{", encoding="utf-8")
        args = ["extract", str(template), str(rendered), "--format", "json"]
        error = expect_error(sc_compose.extract_variables(source_text, "{", format="json"), "ERR_EXTRACT_JSON_MALFORMED")
    else:
        request = sc_compose.ComposeRequest.create(root, mode)
        if case == "render_missing":
            args = ["render", "--root", str(root), "--file", "template.j2"]
            error = expect_error(sc_compose.compose(request), "ERR_RESOLVE_NOT_FOUND")
        elif case == "resolve_missing":
            profile = sc_compose.ComposeMode.profile("agent", "missing")
            request = sc_compose.ComposeRequest.create(root, profile)
            args = ["resolve", "--root", str(root), "--mode", "profile", "--kind", "agent", "--agent", "missing"]
            error = expect_error(sc_compose.resolve_template_path(request), "ERR_RESOLVE_NOT_FOUND")
        elif case == "render_required":
            (root / "template.j2").write_text("---\nrequired_variables:\n  - name\n---\n{{ name }}", encoding="utf-8")
            args = ["render", "--root", str(root), "--file", "template.j2"]
            error = expect_error(sc_compose.compose(request), "ERR_VAL_MISSING_REQUIRED")
        elif case == "validate_frontmatter":
            (root / "template.j2").write_text("---\nrequired: [\n---\nhello", encoding="utf-8")
            args = ["validate", "--root", str(root), "--file", "template.j2"]
            error = expect_error(sc_compose.validate(request), "ERR_CONFIG_PARSE")
        else:
            (root / "template.j2").write_text("@<../outside.j2>", encoding="utf-8")
            args = ["render", "--root", str(root), "--file", "template.j2"]
            error = expect_error(sc_compose.compose(request), "ERR_INCLUDE_ESCAPE")
    cli = cli_run(sc_compose_cli, *args, "--json")
    assert cli.returncode != 0, cli.stdout + cli.stderr
    assert json.dumps(json.loads(error.to_json())) == json.dumps(json.loads(cli.stdout)["diagnostics"][0])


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


def _unbound_mode(tmp_path: Path):
    return sc_compose.ComposePolicy.create(unbound_variable_policy="bogus")


def _json_escape_mode(tmp_path: Path):
    return sc_compose.ComposePolicy.create(json_escape_mode="bogus")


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




# Hints are declared by the error catalogs, rather than copied from results.
_CATALOG = {
    entry["code"]: entry["hint"]
    for name in ("sc-composer.errors.json", "sc-error.errors.json")
    for entry in json.loads((Path(__file__).resolve().parents[3] / "docs/errors" / name).read_text(encoding="utf-8"))["errors"]
}


def _argument(name: str, expected: str, given: str, *, allowed=None, cause=None):
    details = {"argument": {"name": name, "expected": expected, "given": given}}
    if allowed is not None:
        details["allowed"] = allowed
    return {
        "schema": "sc-error/1", "code": "ERR_ARGUMENT", "class": "ARGUMENT",
        "severity": "error", "message": f"argument `{name}` must be {expected}; got {given}",
        "details": details, "hints": [_CATALOG["ERR_ARGUMENT"].format(name=name, expected=expected)],
        "cause": [] if cause is None else [{"message": cause}],
    }


def _io_cause(code: int, kind: str):
    if sys.platform == "win32":
        import ctypes
        message = ctypes.FormatError(code).strip()
    else:
        message = os.strerror(code)
    return {"message": f"{message} (os error {code})", "kind": kind, "os_error": code}


def _render_details(root: Path, filename: str, line_text: str):
    path = canonical(root / filename)
    return {"location": {"template": filename, "line": 1, "column": 4, "line_text": line_text,
                         "path": path, "pass_input_path": None, "pass": None, "site": f"{filename}:1"},
            "include_chain": [path]}


def _expected(row: str, root: Path):
    name_rule = "a non-empty name containing only ASCII letters, digits, '.', '_' or '-'"
    if row == "_invalid_argument":
        return _argument("value", "str, int, float, bool, None, list, tuple or mapping", "set")
    if row == "_invalid_variable_name":
        return _argument("variable name", name_rule, "")
    if row in {"_unknown_mode", "_unbound_mode"}:
        return _argument("unknown-variable policy", "one of error, warn, ignore", "bogus", allowed=["error", "warn", "ignore"])
    if row == "_json_escape_mode":
        return _argument("JSON escape mode", "one of legacy, auto", "bogus", allowed=["legacy", "auto"])
    if row == "_extract_format":
        return _argument("extraction format", "one of xml, json, yaml, toml, raw", "bogus", allowed=["xml", "json", "yaml", "toml", "raw"])
    if row == "_extract_filter":
        return _argument("include", "strings or VariableName instances", "int", cause="TypeError: 'int' object is not an instance of 'str'")
    if row == "_allowed_roots_string":
        return _argument("allowed_roots", "an iterable of paths or ConfiningRoot instances", "str")
    if row == "_missing_template":
        path = str(root / "absent.md.j2")
        canonical_path = canonical(root / "absent.md.j2")
        return {"schema": "sc-error/1", "code": "ERR_RESOLVE_NOT_FOUND", "class": "RESOLVE", "severity": "error",
                "message": f"template path not found: {path}",
                "details": {"path": canonical_path, "attempted_paths": [canonical_path]},
                "hints": [_CATALOG["ERR_RESOLVE_NOT_FOUND"]], "cause": [_io_cause(2, "NotFound")]}
    if row in {"_raised", "_syntax"}:
        raised = row == "_raised"
        code = "ERR_RENDER_RAISED" if raised else "ERR_RENDER_TEMPLATE"
        filename = "r.md.j2" if raised else "s.md.j2"
        line = "{{ raise_exception('boom') }}" if raised else "{{ broken"
        message = "boom" if raised else "syntax error: unexpected end of input, expected end of variable block"
        cause = [{"message": "template raised an exception"}] if raised else []
        return {"schema": "sc-error/1", "code": code, "class": "RENDER", "severity": "error", "message": message,
                "details": _render_details(root, filename, line), "hints": [_CATALOG[code]], "cause": cause}
    if row == "_var_file_big_integer":
        code = "ERR_CONFIG_VARFILE"
        return {"schema": "sc-error/1", "code": code, "class": "CONFIG", "severity": "error",
                "message": "invalid var-file value for `n`: JSON integer 340282366920938463463374607431768211456 is outside the representable range (line 1, column 4)",
                "details": {"path": str(root / "big.yaml")}, "hints": [_CATALOG[code]], "cause": []}
    if row == "_write_to_directory":
        code = "ERR_RENDER_WRITE"
        path = str(root / "out")
        number, kind = (5, "PermissionDenied") if sys.platform == "win32" else (errno.EISDIR, "IsADirectory")
        return {"schema": "sc-error/1", "code": code, "class": "RENDER", "severity": "error", "message": f"failed to write {path}",
                "details": {"path": path}, "hints": ["Use append mode to add to an existing output.", _CATALOG[code]],
                "cause": [_io_cause(number, kind)]}
    if row == "_broken_pack":
        code = "ERR_CONFIG_PARSE"
        path = str(root / "broken" / "template.json")
        return {"schema": "sc-error/1", "code": code, "class": "CONFIG", "severity": "error", "message": f"failed to parse {path}",
                "details": {"path": path}, "hints": [_CATALOG[code]], "cause": [{"message": "EOF while parsing an object at line 1 column 1"}]}
    raise AssertionError(f"unknown trigger {row}")


TRIGGERS = [
    _invalid_argument, _invalid_variable_name, _unknown_mode, _unbound_mode, _json_escape_mode, _extract_format, _extract_filter,
    _allowed_roots_string, _missing_template, _raised, _syntax, _var_file_big_integer,
    _write_to_directory, _broken_pack,
]


@pytest.mark.parametrize("trigger", TRIGGERS, ids=[trigger.__name__ for trigger in TRIGGERS])
def test_trigger_document(trigger, tmp_path: Path) -> None:
    root = tmp_path.resolve()
    expected = _expected(trigger.__name__, root)
    assert_document(expect_error(trigger(root), expected["code"]), expected)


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


def test_catalog_hint_is_the_last_hint_of_every_coded_error(tmp_path: Path) -> None:
    for index, trigger in enumerate(TRIGGERS):
        root = tmp_path / str(index)
        root.mkdir()
        expected = _expected(trigger.__name__, root)
        error = expect_error(trigger(root), expected["code"])
        assert error.hints[-1] == expected["hints"][-1], expected["code"]


def test_every_code_the_adapter_builds_has_a_trigger_or_a_stated_reason(tmp_path: Path) -> None:
    source = "".join(
        path.read_text(encoding="utf-8")
        for path in (Path(__file__).resolve().parents[1] / "src").rglob("*.rs")
    )
    built = {match.group(1).upper() for match in re.finditer(r"codes::(err_[a-z0-9_]+)\(", source)}
    # Empty bodies are rejected earlier by compose, before reaching the adapter.
    unreachable_from_the_wheel = {"ERR_VAL_EMPTY"}
    covered = {_expected(trigger.__name__, tmp_path)["code"] for trigger in TRIGGERS} | unreachable_from_the_wheel
    assert built <= covered, sorted(built - covered)
