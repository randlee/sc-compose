"""One argument table, exercised through real Python entry points.

Composition, packs and reports functions return ScError. Other entry points
retain their legacy raising contract until their assigned migration.
"""

import ast
import json
import re
from pathlib import Path

import pytest
import sc_compose as sc

PACKAGE = Path(__file__).resolve().parents[1]
ROWS = json.loads((PACKAGE / "src/convert/params.json").read_text())
BY_ID = {row["id"]: row for row in ROWS}


# Shared converters are classified by
# the public entry point used in invoke(), never by the observed result.
COMPOSITION_FUNCTIONS = set(re.findall(
    r"wrap_pyfunction!\((\w+), module\)",
    (PACKAGE / "src/functions.rs").read_text(),
))
PACK_REPORT_FUNCTIONS = {
    name
    for source in ("packs.rs", "reports.rs")
    for name in re.findall(r"wrap_pyfunction!\((\w+), module\)", (PACKAGE / "src" / source).read_text())
}
assert len(COMPOSITION_FUNCTIONS) == 26
assert len(PACK_REPORT_FUNCTIONS) == 15
OUTCOME_FUNCTIONS = COMPOSITION_FUNCTIONS | PACK_REPORT_FUNCTIONS
assert len(OUTCOME_FUNCTIONS) == 41


def is_function_row(row):
    row_id = row["id"]
    return (row_id.split(".", 1)[0] in OUTCOME_FUNCTIONS
            or row_id.startswith("convert.contexts.")
            or row_id == "convert.variables")


def assert_argument_document(error, name, expected, given):
    """Check every canonical field and its Python getter at a returned boundary."""
    assert type(error) is sc.ScError
    document = json.loads(error.to_json())
    assert set(document) == {"schema", "code", "class", "severity", "message", "details", "hints", "cause"}
    assert document["schema"] == "sc-error/1"
    assert document["code"] == error.code == "ERR_ARGUMENT"
    assert document["class"] == error.class_name == "ARGUMENT"
    assert document["severity"] == error.severity == "error"
    assert document["message"] == error.message == str(error) == f"argument `{name}` must be {expected}; got {given}"
    assert document["details"] == error.details == {"argument": {"name": name, "expected": expected, "given": given}}
    assert document["hints"] == error.hints == [f"Pass `{name}` as {expected}."]
    assert document["cause"] == error.cause
    assert not isinstance(error, BaseException)
    return document


class BrokenMapping(dict):
    def items(self):
        raise TypeError("controlled mapping iteration")


class BrokenSequence(list):
    def __iter__(self):
        raise TypeError("controlled sequence iteration")


def wrong_value(row_id, kind):
    if row_id == "value.depth":
        value = 0
        for _ in range(129):
            value = [value]
        return value
    if row_id == "value.float":
        return float("nan")
    if row_id == "value.string":
        return "\udcff"
    if row_id == "value.mapping":
        return BrokenMapping(x=1)
    if row_id == "value.sequence":
        return BrokenSequence([1])
    return {"int": lambda: 7, "str": lambda: "wrong", "list": list,
            "dict": dict, "none": lambda: None, "bool": lambda: True,
            "float": lambda: 1.5, "neg": lambda: -1, "big": lambda: 2**70,
            "object": object}[kind]()


def request(root, **kwargs):
    return sc.ComposeRequest(root, sc.ComposeMode.file("template.j2"), **kwargs)


def invoke(row_id, value, root):
    """Inject the table's wrong value at its actual public call site."""
    prefix, parameter = row_id.rsplit(".", 1)
    if prefix in {"VariableName", "ProfileName", "ConfiningRoot"}:
        return getattr(sc, prefix)(value)
    if row_id == "ConfiningRoot.confine.candidate":
        return sc.ConfiningRoot(root).confine(value)
    if row_id == "ComposeMode.file.template_path":
        return sc.ComposeMode.file(value)
    if row_id == "ComposeMode.profile.name":
        return sc.ComposeMode.profile("agent", value)
    if row_id == "enum.profile":
        return sc.ComposeMode.profile(value, "valid")
    if row_id == "enum.runtime":
        return request(root, runtime=value)
    if prefix == "ComposePolicy":
        return sc.ComposePolicy(**{parameter: value})
    if prefix == "PassConfig":
        return sc.PassConfig(value) if parameter == "pass_number" else sc.PassConfig(1, **{parameter: value})
    if prefix == "ComposeRequest":
        if parameter == "root":
            return sc.ComposeRequest(value, sc.ComposeMode.file("template.j2"))
        if parameter == "mode":
            return sc.ComposeRequest(root, value)
        return request(root, **{parameter: value})
    if prefix in {"NamedTemplateAsset", "LoadedTemplateRequest"}:
        kwargs = {"template_name": "row", "template_text": "hello"}
        if prefix == "LoadedTemplateRequest":
            kwargs["context"] = {}
        kwargs[parameter] = value
        return getattr(sc, prefix)(**kwargs)
    if row_id == "convert.supporting_templates.item":
        return sc.LoadedTemplateRequest("row", "hello", {}, [value])
    if row_id in {"extract_variables.include.item", "extract_variables.exclude.item"}:
        field = row_id.split(".")[1]
        return sc.extract_variables("hello", "hello", format="raw", **{field: [value]})
    if row_id == "convert.variable_names.item":
        return sc.PassConfig(1, required_variables=[value])
    if row_id == "convert.passes.item":
        return sc.ComposePolicy(passes=[value])
    if row_id == "convert.allowed_roots.item":
        return sc.ComposePolicy(allowed_roots=[value])
    if row_id.startswith("convert.contexts") or row_id == "render_all.contexts":
        contexts = value
        if row_id == "convert.contexts.item":
            contexts = [value]
        elif row_id == "convert.contexts.pass_number":
            contexts = [(value, {})]
        return sc.render_all(sc.parse_template_document("hello"), contexts)
    if row_id in {"convert.context", "convert.context.key"}:
        return sc.LoadedTemplateRequest("row", "hello", {value: 0} if parameter == "key" else value)
    if row_id == "convert.variables":
        return sc.render_all(sc.parse_template_document("hello"), [(1, value)])
    if row_id == "convert.variables.key":
        return request(root, vars_input={value: 0})
    if row_id in {"convert.metadata", "convert.metadata.key"}:
        return sc.PassConfig(1, metadata={value: 0} if parameter == "key" else value)
    if row_id.startswith("value."):
        node = {value: 0} if row_id == "value.mapping.key" else value
        return sc.Renderer().render("hello", {"node": node})
    if prefix.startswith("Renderer."):
        method = prefix.split(".", 1)[1]
        kwargs = {"open": "[[", "close": "]]"} if method == "with_delimiters" else {"template": "hello", "context": {}}
        if method == "render_named":
            kwargs["name"] = "row"
        kwargs[parameter] = value
        receiver = sc.Renderer if method == "with_delimiters" else sc.Renderer()
        return getattr(receiver, method)(**kwargs)
    if prefix in {"list_examples", "suggest_example", "get_example", "list_templates", "get_template", "add_template"}:
        kwargs = {"data_dir": root} if prefix in {"list_examples", "suggest_example", "get_example"} else {"templates_dir": root}
        if prefix in {"suggest_example", "get_example", "get_template"}:
            kwargs["name"] = "missing"
        if prefix == "add_template":
            kwargs["source"] = root / "source"
        kwargs[parameter] = value
        return getattr(sc, prefix)(**kwargs)
    if prefix in {"reports_init", "reports_smoke", "reports_index", "reports_verify", "report_catalog", "report_render_many", "reports_finalize", "reports_render_spec", "reports_publish_manifest"}:
        kwargs = {"root": root}
        if prefix == "reports_smoke":
            kwargs.update(fixture="fixture.j2", vars="vars.json")
        elif prefix == "report_render_many":
            kwargs.update(id="row", glob="*.txt", output_dir="out")
        elif prefix == "reports_finalize":
            kwargs.update(report_id="row", kind="row", entrypoint="reports/latest/row/index.html")
        elif prefix == "reports_render_spec":
            kwargs["spec_path"] = "spec.toml"
        if parameter == "template_without_family":
            kwargs.update(template=value, family="two")
        else:
            kwargs[parameter] = value
        return getattr(sc, prefix)(**kwargs)
    if prefix in {"compose", "compose_multi_pass", "validate", "resolve_template_path", "resolve_profile", "verify"}:
        kwargs = {"request": request(root)}
        if prefix == "verify":
            kwargs["deployed_path"] = root / "deployed.txt"
        kwargs[parameter] = value
        return getattr(sc, prefix)(**kwargs)
    if prefix == "render_template":
        kwargs = {"template": "hello", "context": {}}
    elif prefix == "extract_variables":
        kwargs = {"template": "hello", "rendered": "hello", "format": "raw"}
    elif prefix == "render_loaded_template":
        kwargs = {"request": sc.LoadedTemplateRequest("row", "hello", {})}
    elif prefix == "parse_template_document":
        kwargs = {"input": "hello"}
    elif prefix == "render_all":
        kwargs = {"parsed": sc.parse_template_document("hello"), "contexts": []}
    elif prefix == "expand_includes":
        kwargs = {"template_path": root / "template.j2", "root": root}
    elif prefix == "collect_variables":
        kwargs = {"env": {}}
    elif prefix == "template_init":
        kwargs = {"path": root / "template.j2", "passes": [(1, {})]}
    elif prefix == "write_composed":
        (root / "valid.j2").write_text("hello", encoding="utf-8")
        kwargs = {"result": sc.compose(sc.ComposeRequest(root, sc.ComposeMode.file("valid.j2")))}
    elif prefix == "frontmatter_init":
        kwargs = {"path": root / "template.j2"}
    elif prefix in {"init_workspace", "lint_templates"}:
        kwargs = {"root": root}
    elif prefix in {"load_allowed_roots", "load_var_file", "to_forward_slash", "input_value_from_yaml", "validate_input_value", "discover_tokens", "discover_tokens_with_brace_count", "discover_all_pass_tokens"}:
        kwargs = {"text": "hello", "brace_count": 2} if prefix == "discover_tokens_with_brace_count" else {}
    else:
        raise AssertionError(f"missing real argument invoker: {row_id}")
    kwargs[parameter] = value
    return getattr(sc, prefix)(**kwargs)


@pytest.mark.parametrize("row,kind", [(row, kind) for row in ROWS for kind in row["wrong"]], ids=[f"{row['id']}:{kind}" for row in ROWS for kind in row["wrong"]])
def test_argument_rows(row, kind, tmp_path):
    value = wrong_value(row["id"], kind)
    if is_function_row(row):
        error = invoke(row["id"], value, tmp_path)
    else:
        with pytest.raises(sc.ScComposeError) as raised:
            invoke(row["id"], value, tmp_path)
        error = raised.value
    assert error.code == "ERR_ARGUMENT"
    given = repr(value) if kind in {"neg", "big"} else type(value).__name__
    if len(given) > 40:
        given = given[:40] + "..."
    assert error.message == f"argument `{row['name']}` must be {row['expected']}; got {given}"
    if is_function_row(row):
        document = assert_argument_document(error, row["name"], row["expected"], given)
        semantic = kind == "str" and row["id"] in {
            "lint_templates.templates", "extract_variables.include", "extract_variables.exclude",
        }
        semantic = semantic or row["id"] in {
            "render_template.context", "validate_input_value.value",
            "report_render_many.template_without_family",
        }
        if semantic:
            assert document["cause"] == []
        else:
            assert len(document["cause"]) == 1
            assert set(document["cause"][0]) == {"message"}
            native = document["cause"][0]["message"]
            exception = "OverflowError" if kind in {"neg", "big"} else "TypeError"
            assert native.startswith(f"{exception}: ")
            assert native != f"{exception}: "
    else:
        assert error.recovery_hints[-1] == f"Pass `{row['name']}` as {row['expected']}."



def test_defaulted_policy_values_are_equivalent():
    omitted = sc.ComposePolicy()
    explicit = sc.ComposePolicy(False, "ignore", None, 32)
    nulls = sc.ComposePolicy(None, None, None, None)
    assert repr(omitted) == repr(explicit) == repr(nulls)
    assert "strict_undeclared_variables=False" in sc.ComposePolicy.__text_signature__
    assert "max_include_depth=32" in sc.ComposePolicy.__text_signature__


def test_every_typed_parameter_has_a_row():
    tree = ast.parse((PACKAGE / "python/sc_compose/_native.pyi").read_text())
    shared = {
        "ComposeMode.profile.kind": "enum.profile",
        "ComposeRequest.runtime": "enum.runtime",
        "compose_file.request": "compose.request",
        "PassConfig.metadata": "convert.metadata",
        "LoadedTemplateRequest.context": "convert.context",
    }
    checked = []
    for node in tree.body:
        methods = node.body if isinstance(node, ast.ClassDef) else [node]
        for method in methods:
            if not isinstance(method, ast.FunctionDef):
                continue
            if method.name.startswith("__") and method.name != "__init__":
                continue
            if any(isinstance(item, ast.Name) and item.id == "property" for item in method.decorator_list):
                continue
            stem = node.name if method.name in {"__init__", "create"} else f"{node.name}.{method.name}"
            if not isinstance(node, ast.ClassDef):
                stem = method.name
            for parameter in [*method.args.posonlyargs, *method.args.args, *method.args.kwonlyargs]:
                if parameter.arg in {"self", "cls"} or parameter.annotation is None:
                    continue
                if ast.unparse(parameter.annotation) == "Any":
                    continue
                row_id = f"{stem}.{parameter.arg}"
                assert shared.get(row_id, row_id) in BY_ID, row_id
                checked.append(row_id)
    assert checked
    assert len(BY_ID) == len(ROWS), "unique argument ids"


@pytest.mark.parametrize("exception", [KeyboardInterrupt, SystemExit, MemoryError])
def test_special_protocol_exceptions_pass_through_unchanged(exception):
    sentinel = exception("controlled caller failure")

    class Broken:
        def __fspath__(self):
            raise sentinel

    with pytest.raises(exception) as raised:
        sc.ConfiningRoot(Broken())
    assert raised.value is sentinel


def test_recursion_error_from_argument_protocol_becomes_argument_error():
    class Broken:
        def __fspath__(self):
            raise RecursionError("controlled caller recursion")

    with pytest.raises(sc.ScComposeError) as raised:
        sc.ConfiningRoot(Broken())
    assert raised.value.code == "ERR_ARGUMENT"
    assert raised.value.message == "argument `path` must be a path; got Broken"
    assert "RecursionError: controlled caller recursion" in str(raised.value.__cause__)


def test_python_mapping_protocol_is_still_accepted():
    from collections import UserDict

    class Mapping(UserDict):
        def __getattr__(self, name):
            raise RuntimeError(f"unexpected instance attribute probe: {name}")

    assert sc.Renderer().render("{{ item }}", UserDict(item="mapped")) == "mapped"
    assert sc.Renderer().render("{{ item }}", Mapping(item="mapped")) == "mapped"


@pytest.mark.parametrize("exception", [KeyboardInterrupt, SystemExit, MemoryError])
def test_exception_str_secondary_special_passes_through_once(exception):
    sentinel = exception("controlled secondary")
    calls = []

    class OriginalError(Exception):
        def __str__(self):
            calls.append("original")
            raise sentinel

    class Broken:
        def __fspath__(self):
            raise OriginalError()

    with pytest.raises(exception) as raised:
        sc.ConfiningRoot(Broken())
    assert raised.value is sentinel
    assert calls == ["original"]


def test_exception_str_ordinary_failure_uses_native_qualified_names_once():
    calls = []

    class SecondaryError(RuntimeError):
        def __str__(self):
            calls.append("secondary")
            raise MemoryError("must not stringify the secondary exception")

    class OriginalError(Exception):
        def __str__(self):
            calls.append("original")
            raise SecondaryError()

    class Broken:
        def __fspath__(self):
            raise OriginalError()

    with pytest.raises(sc.ScComposeError) as raised:
        sc.ConfiningRoot(Broken())
    assert raised.value.code == "ERR_ARGUMENT"
    assert str(raised.value.__cause__) == (
        f"{OriginalError.__qualname__}: __str__ raised {SecondaryError.__qualname__}"
    )
    assert calls == ["original"]


@pytest.mark.parametrize("field", ["include", "exclude", "required_variables"])
@pytest.mark.parametrize("given", ["", "bad/name", "has space"])
def test_invalid_variable_names_keep_the_callers_parameter(field, given):
    if field == "required_variables":
        with pytest.raises(sc.ScComposeError) as raised:
            sc.PassConfig(1, required_variables=[given])
        error = raised.value
    else:
        error = sc.extract_variables("hello", "hello", format="raw", **{field: [given]})
    expected = "a non-empty name containing only ASCII letters, digits, '.', '_' or '-'"
    assert error.code == "ERR_ARGUMENT"
    assert error.message == f"argument `{field}` must be {expected}; got {given}"
    if field == "required_variables":
        assert error.recovery_hints == [f"Pass `{field}` as {expected}."]
        assert error.__cause__ is None
    else:
        document = assert_argument_document(error, field, expected, given)
        assert document["cause"] == []



@pytest.mark.parametrize("exception", [RuntimeError, KeyboardInterrupt, SystemExit, MemoryError])
def test_value_type_names_bypass_hostile_metaclass_metadata(exception):
    calls = []

    class HostileMeta(type):
        def __getattribute__(cls, name):
            if name in {"__name__", "__qualname__"}:
                calls.append(name)
                raise exception("metadata must not be requested dynamically")
            return type.__getattribute__(cls, name)

    class Value(metaclass=HostileMeta):
        pass

    with pytest.raises(sc.ScComposeError) as raised:
        sc.ConfiningRoot(Value())
    assert raised.value.code == "ERR_ARGUMENT"
    assert raised.value.message == "argument `path` must be a path; got Value"
    assert calls == []


@pytest.mark.parametrize("exception", [RuntimeError, KeyboardInterrupt, SystemExit, MemoryError])
@pytest.mark.parametrize("fallback", [False, True])
def test_exception_qualified_names_bypass_hostile_metaclass_metadata(exception, fallback):
    calls = []

    class HostileMeta(type):
        def __getattribute__(cls, name):
            if name in {"__name__", "__qualname__"}:
                calls.append(name)
                raise exception("metadata must not be requested dynamically")
            return type.__getattribute__(cls, name)

    class SecondaryError(RuntimeError, metaclass=HostileMeta):
        def __str__(self):
            calls.append("secondary str")
            raise MemoryError("secondary str must not run")

    class OriginalError(Exception, metaclass=HostileMeta):
        def __str__(self):
            calls.append("original str")
            if fallback:
                raise SecondaryError()
            return "controlled original text"

    class Value:
        def __fspath__(self):
            raise OriginalError()

    with pytest.raises(sc.ScComposeError) as raised:
        sc.ConfiningRoot(Value())
    original = type.__getattribute__(OriginalError, "__qualname__")
    secondary = type.__getattribute__(SecondaryError, "__qualname__")
    expected = f"{original}: __str__ raised {secondary}" if fallback else f"{original}: controlled original text"
    assert raised.value.code == "ERR_ARGUMENT"
    assert raised.value.message == "argument `path` must be a path; got Value"
    assert str(raised.value.__cause__) == expected
    assert calls == ["original str"]


def test_hidden_numeric_protocols_keep_float_first_order_and_do_not_probe_metadata():
    calls = []

    class HidingMeta(type):
        def __getattribute__(cls, name):
            if name in {"__float__", "__index__", "__mro__", "__dict__"}:
                calls.append("metadata")
                raise AttributeError(name)
            return type.__getattribute__(cls, name)

    class Number(metaclass=HidingMeta):
        def __float__(self):
            calls.append("float")
            return 2.5

    class NumericMapping(dict, metaclass=HidingMeta):
        def __float__(self):
            calls.append("float")
            return 2.5

        def items(self):
            raise AssertionError("numeric mapping must not be iterated")

    class Index(metaclass=HidingMeta):
        def __index__(self):
            calls.append("index")
            return 7

    renderer = sc.Renderer()
    for value, expected, event in [(Number(), "2.5", "float"), (NumericMapping(), "2.5", "float"), (Index(), renderer.render("{{ item }}", {"item": 7.0}), "index")]:
        calls.clear()
        assert renderer.render("{{ item }}", {"item": value}) == expected
        assert calls == [event]
    assert renderer.render("{{ item }}", {"item": "2.5"}) == "2.5"
    assert renderer.render("{{ item.name }}", {"item": {"name": "mapped"}}) == "mapped"
    assert renderer.render("{{ item[0] }}", {"item": ["first"]}) == "first"


def test_failing_inherited_float_protocol_keeps_its_real_type_error_once():
    calls = []

    class HidingMeta(type):
        def __getattribute__(cls, name):
            if name in {"__float__", "__index__", "__mro__", "__dict__"}:
                calls.append("metadata")
                raise AttributeError(name)
            return type.__getattribute__(cls, name)

    class Base:
        def __float__(self):
            calls.append("float")
            raise TypeError("controlled float failure")

    class Number(Base, metaclass=HidingMeta):
        pass

    with pytest.raises(sc.ScComposeError) as raised:
        sc.Renderer().render("hello", {"item": Number()})
    assert raised.value.code == "ERR_ARGUMENT"
    assert raised.value.message == "argument `value` must be a finite floating-point value; got Number"
    assert str(raised.value.__cause__) == "TypeError: controlled float failure"
    assert calls == ["float"]


@pytest.mark.parametrize("exception", [KeyboardInterrupt, SystemExit, MemoryError])
def test_numeric_protocol_special_exceptions_keep_identity_and_run_once(exception):
    sentinel = exception("controlled numeric failure")
    calls = []

    class Number:
        def __float__(self):
            calls.append("float")
            raise sentinel

    with pytest.raises(exception) as raised:
        sc.Renderer().render("hello", {"item": Number()})
    assert raised.value is sentinel
    assert calls == ["float"]
