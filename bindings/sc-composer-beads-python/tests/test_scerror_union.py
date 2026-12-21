import ast
from pathlib import Path

import sc_composer_beads as beads


def test_every_module_function_returns_an_scerror_union() -> None:
    stub = Path(__file__).parents[1] / "python/sc_composer_beads/_native.pyi"
    tree = ast.parse(stub.read_text(encoding="utf-8"))
    expected = {
        "execute", "load_allowed_roots", "render", "validate", "preview_pour",
        "pour", "pour_formula", "preview_attach", "attach", "repour", "preview_repour",
    }
    functions = [node for node in tree.body if isinstance(node, ast.FunctionDef)]
    assert {node.name for node in functions} == expected
    for node in functions:
        assert node.returns is not None
        annotation = ast.unparse(node.returns)
        assert " | ScError" in annotation, node.name


def test_missing_settings_start_returns_io_error_with_cause(tmp_path: Path) -> None:
    missing = tmp_path / "missing"
    result = beads.load_allowed_roots(missing)
    assert type(result) is beads.ScError
    assert result.code == "ERR_IO"
    assert result.details["path"] == str(missing)
    assert result.cause[0]["kind"] == "NotFound"
