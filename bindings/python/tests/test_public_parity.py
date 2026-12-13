"""The native module, package exports and stubs describe one public surface."""

import ast
import inspect
from pathlib import Path

import sc_compose
from sc_compose import _native


ROOT = Path(__file__).resolve().parents[1]


def test_compose_file_is_compose_alias():
    assert sc_compose.compose_file is sc_compose.compose
    assert sc_compose.compose_file.__name__ == "compose"


def test_module_all_and_stub_have_the_same_public_names():
    native = {name for name in vars(_native) if not name.startswith("_")}
    expected = native | {"XmlPathSegment"}
    assert set(sc_compose.__all__) == expected
    assert all(hasattr(sc_compose, name) for name in expected)
    stub = ast.parse((ROOT / "python/sc_compose/_native.pyi").read_text(encoding="utf-8"))
    names = {node.name for node in stub.body if isinstance(node, (ast.ClassDef, ast.FunctionDef))}
    names.update(node.target.id for node in stub.body if isinstance(node, ast.AnnAssign))
    names.update(target.id for node in stub.body if isinstance(node, ast.Assign) for target in node.targets if isinstance(target, ast.Name))
    assert names == expected


def test_json_escape_mode_is_exported_and_typed():
    assert sc_compose.JsonEscapeMode.AUTO == "auto"
    assert sc_compose.JsonEscapeMode.LEGACY == "legacy"
    assert "json_escape_mode" in inspect.signature(sc_compose.ComposePolicy).parameters
    assert sc_compose.ComposePolicy(json_escape_mode="legacy").json_escape_mode == "legacy"
    stub = ast.parse((ROOT / "python/sc_compose/_native.pyi").read_text(encoding="utf-8"))
    policy = next(node for node in stub.body if isinstance(node, ast.ClassDef) and node.name == "ComposePolicy")
    constructor = next(node for node in policy.body if isinstance(node, ast.FunctionDef) and node.name == "__init__")
    assert "json_escape_mode" in {arg.arg for arg in constructor.args.args + constructor.args.kwonlyargs}
    assert any(isinstance(node, ast.FunctionDef) and node.name == "json_escape_mode" for node in policy.body)


def test_readme_example_runs(capsys):
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    example = readme.split("```python\n", 1)[1].split("```", 1)[0]
    exec(compile(example, "README.md example", "exec"), {})
    assert capsys.readouterr().out == "Hello world\n"


def test_render_all_has_its_own_docstring():
    assert "parsed multi-pass template" in (sc_compose.render_all.__doc__ or "")
    assert "parsed multi-pass template" not in (sc_compose.compose.__doc__ or "")
