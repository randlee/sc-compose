"""The type factories and methods return canonical errors as values."""
import json
from pathlib import Path

import pytest
import sc_compose as sc


BAD = object()
PARAMS = {
    row["id"]: row
    for row in json.loads((Path(__file__).resolve().parents[1] / "src/convert/params.json").read_text())
}


def test_creators_replace_the_fallible_constructors():
    for cls in (sc.VariableName, sc.ProfileName, sc.ConfiningRoot, sc.ComposePolicy,
                sc.PassConfig, sc.ComposeRequest, sc.NamedTemplateAsset, sc.LoadedTemplateRequest):
        assert callable(cls.create)
        with pytest.raises(TypeError):
            cls()


def _cases(tmp_path):
    root = sc.ConfiningRoot.create(tmp_path)
    renderer = sc.Renderer()
    return [
        ("VariableName.value", lambda: sc.VariableName.create(BAD)),
        ("ProfileName.value", lambda: sc.ProfileName.create(BAD)),
        ("ConfiningRoot.path", lambda: sc.ConfiningRoot.create(BAD)),
        ("ComposePolicy.strict_undeclared_variables", lambda: sc.ComposePolicy.create(strict_undeclared_variables=BAD)),
        ("PassConfig.pass_number", lambda: sc.PassConfig.create(BAD)),
        ("ComposeRequest.mode", lambda: sc.ComposeRequest.create(tmp_path, BAD)),
        ("NamedTemplateAsset.template_name", lambda: sc.NamedTemplateAsset.create(BAD, "x")),
        ("LoadedTemplateRequest.template_name", lambda: sc.LoadedTemplateRequest.create(BAD, "x", {})),
        ("ConfiningRoot.confine.candidate", lambda: root.confine(BAD)),
        ("ComposeMode.file.template_path", lambda: sc.ComposeMode.file(BAD)),
        ("enum.profile", lambda: sc.ComposeMode.profile(BAD, "n")),
        ("Renderer.with_delimiters.open", lambda: sc.Renderer.with_delimiters(BAD, "}}")),
        ("Renderer.render.template", lambda: renderer.render(BAD, {})),
        ("Renderer.render_named.name", lambda: renderer.render_named(BAD, "x", {})),
    ]


@pytest.mark.parametrize("index", range(14))
def test_wrong_types_return_complete_error(index, tmp_path):
    row_id, call = _cases(tmp_path)[index]
    result = call()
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


def test_library_errors_and_values(tmp_path):
    result = sc.ConfiningRoot.create(tmp_path / "absent")
    assert type(result) is sc.ScError
    assert result.code == "ERR_IO"
    renderer = sc.Renderer()
    result = renderer.render("{% if %}", {})
    assert type(result) is sc.ScError
    assert result.code == "ERR_RENDER_TEMPLATE"
    assert renderer.render("hi {{ x }}", {"x": 1}) == "hi 1"
    assert isinstance(sc.VariableName.create("v"), sc.VariableName)


def test_reprs_name_create():
    assert repr(sc.VariableName.create("v")) == 'VariableName.create("v")'
    assert repr(sc.ProfileName.create("p")) == 'ProfileName.create("p")'
    assert repr(sc.ComposePolicy.create()).startswith("ComposePolicy.create(")
    assert repr(sc.PassConfig.create(1)).startswith("PassConfig.create(")
