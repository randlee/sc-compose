"""Composition boundaries return the shared error document without raising it."""
import json
import re
from pathlib import Path

import pytest
import sc_compose as sc

from _errors import StartsWith, assert_document


BAD = object()
CASES = [
    ("lint_templates", (), {"templates": BAD}, "lint_templates.templates"),
    ("compose", (BAD,), {}, "compose.request"),
    ("compose_multi_pass", (BAD,), {}, "compose_multi_pass.request"),
    ("validate", (BAD,), {}, "validate.request"),
    ("resolve_template_path", (BAD,), {}, "resolve_template_path.request"),
    ("resolve_profile", (BAD,), {}, "resolve_profile.request"),
    ("render_template", (BAD, {}), {}, "render_template.template"),
    ("extract_variables", (BAD, ""), {}, "extract_variables.template"),
    ("render_loaded_template", (BAD,), {}, "render_loaded_template.request"),
    ("parse_template_document", (BAD,), {}, "parse_template_document.input"),
    ("render_all", (BAD, []), {}, "render_all.parsed"),
    ("verify", (BAD, "output"), {}, "verify.request"),
    ("expand_includes", (BAD, "."), {}, "expand_includes.template_path"),
    ("load_allowed_roots", (BAD,), {}, "load_allowed_roots.start"),
    ("collect_variables", (), {"var": BAD}, "collect_variables.var"),
    ("load_var_file", (BAD,), {}, "load_var_file.path"),
    ("template_init", (BAD, []), {}, "template_init.path"),
    ("write_composed", (BAD,), {}, "write_composed.result"),
    ("frontmatter_init", (BAD,), {}, "frontmatter_init.path"),
    ("init_workspace", (BAD,), {}, "init_workspace.root"),
    ("validate_input_value", (BAD,), {}, "validate_input_value.value"),
    ("input_value_from_yaml", (BAD,), {}, "input_value_from_yaml.input"),
    ("to_forward_slash", (BAD,), {}, "to_forward_slash.path"),
    ("discover_tokens", (BAD,), {}, "discover_tokens.text"),
    ("discover_tokens_with_brace_count", (BAD, 2), {}, "discover_tokens_with_brace_count.text"),
    ("discover_all_pass_tokens", (BAD,), {}, "discover_all_pass_tokens.parsed"),
]
SOURCE = Path(__file__).resolve().parents[1] / "src"
PARAMS = {row["id"]: row for row in json.loads((SOURCE / "convert/params.json").read_text())}


def test_composition_cases_cover_every_registered_function():
    registered = set(re.findall(r"wrap_pyfunction!\((\w+), module\)", (SOURCE / "functions.rs").read_text()))
    assert len(CASES) == len(registered) == 26
    assert {name for name, *_ in CASES} == registered
    assert sc.compose_file is sc.compose


@pytest.mark.parametrize("name,args,kwargs,row_id", CASES, ids=[row[0] for row in CASES])
def test_composition_wrong_types_return_complete_error(name, args, kwargs, row_id):
    result = getattr(sc, name)(*args, **kwargs)
    assert type(result) is sc.ScError
    document = json.loads(result.to_json())
    assert document["code"] == result.code == "ERR_ARGUMENT"
    assert document["class"] == result.class_name
    assert document["severity"] == result.severity == "error"
    assert document["message"] == result.message == str(result)
    assert document["details"] == result.details
    assert document["hints"] == result.hints
    assert document["cause"] == result.cause
    row = PARAMS[row_id]
    assert result.details["argument"] == {"name": row["name"], "expected": row["expected"], "given": "object"}
    assert result.hints
    assert not isinstance(result, BaseException)
    expected = {
        "schema": "sc-error/1", "code": "ERR_ARGUMENT", "class": "ARGUMENT",
        "severity": "error",
        "message": f"argument `{row['name']}` must be {row['expected']}; got object",
        "details": {"argument": {"name": row["name"], "expected": row["expected"], "given": "object"}},
        "hints": [f"Pass `{row['name']}` as {row['expected']}."],
        "cause": [] if row_id == "validate_input_value.value" else [{"message": StartsWith("TypeError:")}],
    }
    assert_document(result, expected)


def test_composition_success_and_library_error_are_values(tmp_path):
    assert sc.render_template("hello {{ name }}", {"name": "Ada"}) == "hello Ada"
    assert sc.validate_input_value({"nested": [1, True, None]}) is None
    result = sc.load_var_file(tmp_path / "absent.yaml")
    assert type(result) is sc.ScError
    assert result.code == "ERR_IO"
    document = json.loads(result.to_json())
    assert document["cause"] == result.cause
    assert result.cause[0]["kind"] == "NotFound"
    assert result.details["path"] == str(tmp_path / "absent.yaml")


def test_composition_call_shape_errors_still_raise():
    with pytest.raises(TypeError):
        sc.render_template()
    with pytest.raises(TypeError):
        sc.render_template("hello", {}, unknown=True)
