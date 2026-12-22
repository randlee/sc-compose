"""The type stub declares ScError as a possible return of every fallible callable."""

from __future__ import annotations

import ast
import re
from pathlib import Path

PACKAGE = Path(__file__).resolve().parents[1]
STUB = PACKAGE / "python/sc_compose/_native.pyi"
INIT = PACKAGE / "python/sc_compose/__init__.py"
CONSTRUCTED = {
    "VariableName",
    "ProfileName",
    "ConfiningRoot",
    "ComposePolicy",
    "PassConfig",
    "ComposeRequest",
    "NamedTemplateAsset",
    "LoadedTemplateRequest",
}
OLD_EXCEPTIONS = {
    "ScComposeError",
    "ScRenderError",
    "ScValidationError",
    "ScResolveError",
    "ScIncludeError",
    "ScConfigError",
}


def _stub() -> ast.Module:
    return ast.parse(STUB.read_text(encoding="utf-8"))


def _is_property(method: ast.FunctionDef) -> bool:
    return any(isinstance(item, ast.Name) and item.id == "property" for item in method.decorator_list)


def _has_scerror(returns: ast.expr | None) -> bool:
    if returns is None:
        return False
    members = [returns]
    while members:
        member = members.pop()
        if isinstance(member, ast.BinOp) and isinstance(member.op, ast.BitOr):
            members.extend([member.left, member.right])
        elif isinstance(member, ast.Name) and member.id == "ScError":
            return True
    return False


def _first_member(returns: ast.expr) -> ast.expr:
    while isinstance(returns, ast.BinOp) and isinstance(returns.op, ast.BitOr):
        returns = returns.left
    return returns


def test_every_fallible_def_returns_scerror_union() -> None:
    missing = []
    for node in _stub().body:
        if isinstance(node, ast.FunctionDef) and not _has_scerror(node.returns):
            missing.append(node.name)
        if isinstance(node, ast.ClassDef) and node.name != "ScError":
            for method in node.body:
                if not isinstance(method, ast.FunctionDef) or _is_property(method):
                    continue
                if method.name.startswith("__") and method.name.endswith("__"):
                    continue
                if node.name == "Renderer" and method.name == "__init__":
                    continue
                if not _has_scerror(method.returns):
                    missing.append(f"{node.name}.{method.name}")
    assert missing == []


def test_the_success_type_stays_the_first_union_member() -> None:
    for node in _stub().body:
        if isinstance(node, ast.FunctionDef) and node.returns is not None:
            assert ast.unparse(_first_member(node.returns)) != "ScError", node.name


def test_constructors_are_create_only() -> None:
    classes = {node.name: node for node in _stub().body if isinstance(node, ast.ClassDef)}
    for name in CONSTRUCTED:
        methods = {method.name: method for method in classes[name].body if isinstance(method, ast.FunctionDef)}
        assert "__init__" not in methods, name
        create = methods["create"]
        assert [ast.unparse(item) for item in create.decorator_list] == ["staticmethod"], name
        assert ast.unparse(create.returns) == f"{name} | ScError", name
    renderer = {method.name for method in classes["Renderer"].body if isinstance(method, ast.FunctionDef)}
    assert "__init__" in renderer


def test_defs_equal_registered_functions() -> None:
    registered = {"compose_file"}
    for source in ("functions.rs", "packs.rs", "reports.rs"):
        text = (PACKAGE / "src" / source).read_text(encoding="utf-8")
        registered |= set(re.findall(r"wrap_pyfunction!\((\w+),", text))
    declared = {node.name for node in _stub().body if isinstance(node, ast.FunctionDef)}
    assert declared == registered


def test_all_exports_scerror_not_old_names() -> None:
    tree = ast.parse(INIT.read_text(encoding="utf-8"))
    exported = next(
        {item.value for item in node.value.elts}
        for node in tree.body
        if isinstance(node, ast.Assign) and any(getattr(t, "id", "") == "__all__" for t in node.targets)
    )
    assert "ScError" in exported
    assert exported.isdisjoint(OLD_EXCEPTIONS)
    stub_classes = {node.name for node in _stub().body if isinstance(node, ast.ClassDef)}
    assert "ScError" in stub_classes
    assert stub_classes.isdisjoint(OLD_EXCEPTIONS)
