from __future__ import annotations

import json
import os
import sys
import textwrap
from pathlib import Path
from types import MappingProxyType

import pytest

import sc_compose

from _cli import run_with_failure_output
from _errors import expect_error

FIXTURE_ROOT = (
    Path(__file__).resolve().parents[3]
    / "crates"
    / "sc-composer"
    / "tests"
    / "fixtures"
    / "reverse-extract"
)
TEAM_LEAD_SENDER = (FIXTURE_ROOT / "team-lead-sender.txt").read_text(
    encoding="utf-8"
).strip()


def write(path: Path, contents: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    # Byte write: text-mode writes translate "\n" to CRLF on Windows, while the
    # renderer correctly retains template bytes and the tests assert exact LF.
    path.write_bytes(textwrap.dedent(contents).encode("utf-8"))


def make_file_request(root: Path, name: str, **kwargs: object) -> sc_compose.ComposeRequest:
    return sc_compose.ComposeRequest.create(
        root=root,
        mode=sc_compose.ComposeMode.file(name),
        **kwargs,
    )


def test_import_surface_exposes_c2_api() -> None:
    required = [
        "BUILTIN_VARIABLE_NAMES",
        "ComposeMode",
        "ComposePolicy",
        "ComposeRequest",
        "ComposeResult",
        "ConfiningRoot",
        "Diagnostic",
        "DiagnosticCode",
        "DiagnosticSeverity",
        "JsonEscapeMode",
        "ExpandedTemplate",
        "ExtractionDiagnostic",
        "ExtractionPathSegment",
        "ExtractionOccurrence",
        "ExtractionReport",
        "ExtractionSource",
        "Frontmatter",
        "FrontmatterInitResult",
        "InitResult",
        "WriteResult",
        "LoadedTemplateRequest",
        "NamedTemplateAsset",
        "PassConfig",
        "ParsedTemplate",
        "ProfileKind",
        "ProfileName",
        "Renderer",
        "RenderedArtifact",
        "ResolveResult",
        "ResolverPolicy",
        "RuntimeKind",
        "ScError",
        "UnknownVariablePolicy",
        "ValidationReport",
        "VariableName",
        "VariableSource",
        "VerifyResult",
        "XmlPathSegment",
        "compose",
        "compose_file",
        "collect_variables",
        "discover_all_pass_tokens",
        "discover_tokens",
        "discover_tokens_with_brace_count",
        "expand_includes",
        "extract_variables",
        "frontmatter_init",
        "init_workspace",
        "load_var_file",
        "input_value_from_yaml",
        "parse_template_document",
        "render_all",
        "render_loaded_template",
        "render_template",
        "resolve_profile",
        "resolve_template_path",
        "to_forward_slash",
        "validate",
        "validate_input_value",
        "verify",
        "template_init",
        "write_composed",
    ]

    for name in required:
        assert getattr(sc_compose, name) is not None

    for runtime in ["CLAUDE", "HERMES", "CODEX", "GEMINI", "OPENCODE"]:
        assert getattr(sc_compose.RuntimeKind, runtime) == runtime.lower()
    for code in [
        "ERR_EXTRACT_FORMAT_UNSUPPORTED",
        "ERR_EXTRACT_TEMPLATE_UNSUPPORTED",
        "ERR_EXTRACT_XML_ELEMENT_MISMATCH",
        "ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH",
        "ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH",
        "ERR_EXTRACT_XML_STATIC_MISMATCH",
        "ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED",
        "ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME",
        "ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED",
        "ERR_EXTRACT_JSON_MALFORMED",
        "ERR_EXTRACT_JSON_DUPLICATE_KEY",
        "ERR_EXTRACT_JSON_PATH_MISSING",
        "ERR_EXTRACT_JSON_SHAPE_MISMATCH",
        "ERR_EXTRACT_JSON_VALUE_UNSUPPORTED",
        "ERR_EXTRACT_JSON_AMBIGUOUS",
        "ERR_EXTRACT_YAML_MALFORMED",
        "ERR_EXTRACT_YAML_DUPLICATE_KEY",
        "ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED",
        "ERR_EXTRACT_YAML_DOCUMENT_STREAM",
        "ERR_EXTRACT_YAML_PATH_MISSING",
        "ERR_EXTRACT_YAML_SHAPE_MISMATCH",
        "ERR_EXTRACT_YAML_VALUE_UNSUPPORTED",
        "ERR_EXTRACT_YAML_AMBIGUOUS",
        "ERR_EXTRACT_TOML_MALFORMED",
        "ERR_EXTRACT_INPUT_LIMIT",
        "ERR_EXTRACT_TOML_DUPLICATE_KEY",
        "ERR_EXTRACT_TOML_PATH_MISSING",
        "ERR_EXTRACT_TOML_SHAPE_MISMATCH",
        "ERR_EXTRACT_TOML_VALUE_UNSUPPORTED",
        "ERR_EXTRACT_TOML_AMBIGUOUS",
        "WARN_EXTRACT_DIRTY_PREFIX_STRIPPED",
    ]:
        assert getattr(sc_compose.DiagnosticCode, code) == code

    assert sc_compose.JsonEscapeMode.AUTO == "auto"
    assert sc_compose.JsonEscapeMode.LEGACY == "legacy"
    policy = sc_compose.ComposePolicy.create(json_escape_mode=sc_compose.JsonEscapeMode.LEGACY)
    assert policy.json_escape_mode == "legacy"


def test_python_context_conversion_bounds_depth_and_detects_cycles() -> None:
    nested: object = None
    for _ in range(128):
        nested = [nested]

    nested_error = sc_compose.render_template("constant", {"nested": nested})
    assert type(nested_error) is sc_compose.ScError
    assert nested_error.code == "ERR_ARGUMENT"

    cycle: list[object] = []
    cycle.append(cycle)
    cycle_error = sc_compose.render_template("constant", {"cycle": cycle})
    assert type(cycle_error) is sc_compose.ScError
    assert cycle_error.code == "ERR_ARGUMENT"


def test_python_context_conversion_accepts_mappings_and_tuples_but_rejects_other_iterables() -> None:
    context = MappingProxyType({"profile": MappingProxyType({"name": "Ada"})})
    assert sc_compose.render_template("{{ profile.name }}", context) == "Ada"
    assert sc_compose.render_template("{{ values[1] }}", {"values": (1, 2)}) == "2"

    for invalid in (iter([1, 2]), 2**100, -(2**100)):
        unsupported_error = sc_compose.render_template("constant", {"value": invalid})
        assert type(unsupported_error) is sc_compose.ScError
        assert unsupported_error.code == "ERR_ARGUMENT"


@pytest.mark.parametrize("scalar", [".inf", ".nan"])
def test_load_var_file_invalid_object_shape_keeps_config_exception(tmp_path: Path, scalar: str) -> None:
    variables = tmp_path / "variables.yaml"
    variables.write_text(f"value: {scalar}\n", encoding="utf-8")
    caught = sc_compose.load_var_file(variables)
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "CONFIG"
    assert caught.code == "ERR_VAL_OBJECT_SHAPE"


def test_load_var_file_read_error_preserves_recovery_hint(tmp_path: Path) -> None:
    missing = tmp_path / "missing.json"
    caught = sc_compose.load_var_file(missing)
    assert type(caught) is sc_compose.ScError

    assert caught.code == "ERR_IO"
    assert caught.hints == [
        f"inspect {missing}",
        "Check that the path in details exists, is the right kind of file and is readable or writable by this user, then retry.",
    ]


def test_load_var_file_read_error_preserves_source_chain(tmp_path: Path) -> None:
    caught = sc_compose.load_var_file(tmp_path / "missing.json")
    assert type(caught) is sc_compose.ScError

    assert caught.cause
    assert caught.cause[0]["message"]
    assert caught.cause[0]["kind"] == "NotFound"


def test_collect_variables_handles_environment_without_racing_process_state() -> None:
    if not hasattr(os, "environb"):
        pytest.skip("non-Unicode process environments are supported on Unix only")

    package_root = Path(sc_compose.__file__).resolve().parent.parent
    environment = {b"PYTHONPATH": os.fsencode(package_root)}
    environment[b"SC_COMPOSE_TEST_NONUNICODE"] = b"\xff"
    script = textwrap.dedent(
        """
        import json
        import sys
        import sc_compose
        values = sc_compose.collect_variables(env_prefix=sys.argv[1] or None)
        if sys.argv[1]:
            assert type(values) is sc_compose.ScError
            print(json.dumps({"type": type(values).__name__, "code": values.code}))
        else:
            assert values == {}
            print(json.dumps({"values": values}))
        """
    )

    without_prefix = run_with_failure_output(
        [sys.executable, "-c", script, ""],
        purpose="non-Unicode environment child without prefix",
        env=environment,
        capture_output=True,
        text=True,
    )
    with_prefix = run_with_failure_output(
        [sys.executable, "-c", script, "SC_"],
        purpose="non-Unicode environment child with prefix",
        env=environment,
        capture_output=True,
        text=True,
    )

    assert without_prefix.returncode == 0, without_prefix.stderr
    assert without_prefix.stdout.strip() == '{"values": {}}'
    assert with_prefix.returncode == 0, with_prefix.stderr
    assert with_prefix.stdout.strip() == (
        '{"type": "ScError", "code": "ERR_ARGUMENT"}'
    )


@pytest.mark.parametrize("brace_count", [2**62, 2**64 - 1])
def test_huge_brace_count_returns_empty_without_aborting(brace_count: int) -> None:
    script = (
        "import sc_compose; "
        "print([str(token) for token in "
        "sc_compose.discover_tokens_with_brace_count('{{ a }}', "
        f"{brace_count})])"
    )
    child = run_with_failure_output(
        [sys.executable, "-c", script],
        purpose="huge brace-count discovery",
        capture_output=True,
        text=True,
    )
    assert child.returncode == 0, child.stderr
    assert child.stdout.strip() == "[]"


def test_mapping_mutation_during_conversion_does_not_panic() -> None:
    script = textwrap.dedent(
        """
        import pathlib
        import sc_compose

        holder = {}

        class MutatingMap(dict):
            def items(self):
                holder['outer']['later'] = 'added'
                return dict.items(self)

        def make_outer():
            outer = {'nested': MutatingMap(value='ok')}
            holder['outer'] = outer
            return outer

        rendered = sc_compose.render_template('constant', make_outer())
        request = sc_compose.ComposeRequest.create(
            pathlib.Path('.'), sc_compose.ComposeMode.file('template.md.j2'),
            vars_input=make_outer(),
        )
        assert type(rendered) is sc_compose.ScError
        assert rendered.code != "ERR_INTERNAL"
        assert "dictionary changed size" in rendered.cause[0]["message"]
        assert isinstance(request, sc_compose.ComposeRequest)
        print('ok')
        """
    )
    child = run_with_failure_output(
        [sys.executable, "-c", script],
        purpose="mapping mutation during conversion",
        capture_output=True,
        text=True,
    )
    assert child.returncode == 0, child.stderr
    assert child.stdout.strip() == "ok"
    assert "panic" not in child.stderr.lower()


def test_collect_variables_uses_shared_key_value_parser() -> None:
    assert sc_compose.collect_variables(var=["first=value=tail"]) == {
        "first": "value=tail"
    }

    caught = sc_compose.collect_variables(var=["missing-separator"])
    assert type(caught) is sc_compose.ScError

    assert caught.code == "ERR_ARGUMENT"
    assert caught.message == "argument `var` must be NAME=VALUE; got missing-separator"


def test_invalid_var_keeps_exact_exception_string_and_code() -> None:
    caught = sc_compose.collect_variables(var=["missing-separator"])
    assert type(caught) is sc_compose.ScError

    message = "argument `var` must be NAME=VALUE; got missing-separator"
    assert caught.code == "ERR_ARGUMENT"
    assert str(caught) == caught.message == message
    assert caught.hints == ["Pass `var` as NAME=VALUE."]
    assert caught.details["argument"] == {"name": "var", "expected": "NAME=VALUE", "given": "missing-separator"}
    assert "extraction" not in caught.details
    document = json.loads(caught.to_json())
    assert document["message"] == message
    assert document["hints"] == caught.hints
    assert document["details"] == caught.details
    assert document["cause"] == caught.cause
    assert caught.cause == []


def test_readme_python_example_prints_render_template_result(capsys: pytest.CaptureFixture[str]) -> None:
    readme = Path(__file__).resolve().parents[1] / "README.md"
    example = readme.read_text(encoding="utf-8").split("## Example", maxsplit=1)[1]
    code = example.split("```python\n", maxsplit=1)[1].split("```", maxsplit=1)[0]

    exec(compile(code, str(readme), "exec"), {})

    assert capsys.readouterr().out == "Hello world\n"


def test_resolve_profile_supports_hermes_layout(tmp_path: Path) -> None:
    write(tmp_path / ".hermes" / "agents" / "skillrx.md", "Hermes profile\n")

    request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=sc_compose.ComposeMode.profile(sc_compose.ProfileKind.AGENT, "skillrx"),
        runtime=sc_compose.RuntimeKind.HERMES,
    )

    result = sc_compose.resolve_profile(request)

    assert Path(result.resolved_path).parts[-3:] == (".hermes", "agents", "skillrx.md")


def test_extraction_report_preserves_values_provenance_and_filters() -> None:
    template = (
        '<root id="{{ id }}">'
        "<item>{{ first }}</item>"
        "<item>{{ second }}</item>"
        "<name>Hello {{ name }}!</name>"
        "</root>"
    )
    rendered = (
        '<root id="42">'
        "<item>one</item>"
        "<item>two</item>"
        "<name>Hello Ada!</name>"
        "</root>"
    )

    report = sc_compose.extract_variables(template, rendered)

    assert isinstance(report, sc_compose.ExtractionReport)
    assert report.values == {
        "first": "one",
        "id": "42",
        "name": "Ada",
        "second": "two",
    }
    assert report.confidence > 0.75
    assert report.diagnostics == []

    by_variable = {occurrence.variable: occurrence for occurrence in report.occurrences}
    assert by_variable["id"].source.kind == "attribute"
    assert by_variable["id"].source.name == "id"
    assert by_variable["id"].rendered_text == "42"
    assert by_variable["name"].source.kind == "text_node"
    assert by_variable["name"].path[-1].kind == "element"
    assert by_variable["name"].path[-1].name == "name"

    first_item = by_variable["first"].path[-1]
    second_item = by_variable["second"].path[-1]
    assert first_item.ordinal == 0
    assert second_item.ordinal == 1

    included = sc_compose.extract_variables(
        template, rendered, include=["name", "id"]
    )
    assert included.values == {"id": "42", "name": "Ada"}

    excluded = sc_compose.extract_variables(template, rendered, exclude=["id"])
    assert "id" not in excluded.values
    assert {occurrence.variable for occurrence in excluded.occurrences} == {
        "first",
        "name",
        "second",
    }


def test_xml_block_extraction_preserves_canonical_mixed_content() -> None:
    template, rendered = fixture_pair("xml-blocks")

    report = sc_compose.extract_variables(template, rendered)

    assert report.values["description"] == (
        "Fix the XML extractor in <code>sc-compose</code> and preserve "
        "&amp; review evidence."
    )
    assert report.values["references"] == (
        '<issue number="193">Gap 1</issue>'
        "<link>https://github.com/randlee/sc-compose/issues/193</link>"
    )
    by_variable = {occurrence.variable: occurrence for occurrence in report.occurrences}
    assert by_variable["references"].source.kind == "element_content"
    assert by_variable["references"].rendered_text == report.values["references"]


def test_extraction_fails_closed_for_unsupported_syntax() -> None:
    caught = sc_compose.extract_variables(
        "<root>{% if enabled %}{{ value }}{% endif %}</root>",
        "<root>yes</root>",
    )
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "EXTRACT"

    assert caught.code == "ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED"
    assert caught.details["extraction"]["kind"] == "unsupported"
    assert caught.details["extraction"]["message"]
    assert caught.hints


def test_raw_extraction_matches_markdown_and_reports_text_spans() -> None:
    template = "# {{ title }}\n\nOwner: {{ owner }}\n\n\\*Important\\*: {{ note }}\n"
    rendered = "# Launch Plan\n\nOwner: Ada\n\n\\*Important\\*: review\n"

    report = sc_compose.extract_variables(template, rendered, format="raw")

    assert report.values == {"note": "review", "owner": "Ada", "title": "Launch Plan"}
    assert report.diagnostics == []
    title = report.occurrences[0]
    assert title.variable == "title"
    assert title.source.kind == "text_span"
    segment = title.path[0]
    assert segment.kind == "text_span"
    assert (segment.byte_start, segment.byte_end) == (2, 13)
    assert (segment.line, segment.column) == (1, 3)
    assert report.occurrences[1].path[0].line == 3
    assert report.occurrences[2].variable == "note"
    assert report.occurrences[2].path[0].line == 5

    included = sc_compose.extract_variables(
        template, rendered, format="raw", include=["owner"]
    )
    assert included.values == {"owner": "Ada"}
    assert [occurrence.variable for occurrence in included.occurrences] == ["owner"]


def test_raw_extraction_preserves_shared_matcher_fail_closed_codes() -> None:
    cases = [
        ("Hello {{ name }}", "Goodbye Ada", "ERR_EXTRACT_RAW_STATIC_MISMATCH"),
        ("{% if enabled %}{{ value }}{% endif %}", "yes", "ERR_EXTRACT_TEMPLATE_UNSUPPORTED"),
        ("{{ first }}{{ second }}", "AdaJones", "ERR_EXTRACT_AMBIGUOUS"),
    ]
    for template, rendered, code in cases:
        caught = sc_compose.extract_variables(template, rendered, format="raw")
        assert type(caught) is sc_compose.ScError
        assert caught.class_name == "EXTRACT"
        assert caught.code == code


def test_json_extraction_matches_the_shared_rust_contract() -> None:
    report = sc_compose.extract_variables(
        '{"items":[{"name":"{{ name }}"}]}',
        '{"items":[{"name":"Ada"}]}',
        format="json",
    )

    assert report.values == {"name": "Ada"}
    occurrence = report.occurrences[0]
    assert occurrence.source.kind == "string_value"
    assert [(segment.kind, segment.name, segment.ordinal) for segment in occurrence.path] == [
        ("object_key", "items", None),
        ("array_index", "0", 0),
        ("object_key", "name", None),
    ]


def test_json_extraction_preserves_boundary_diagnostics() -> None:
    malformed = sc_compose.extract_variables(
        '{"name":"{{ name }}"}',
        '{"name":"Ada"',
        format="json",
    )
    assert type(malformed) is sc_compose.ScError
    assert malformed.class_name == "EXTRACT"
    assert malformed.code == "ERR_EXTRACT_JSON_MALFORMED"
    assert malformed.hints

    unsupported = sc_compose.extract_variables("{}", "{}", format="ini")
    assert type(unsupported) is sc_compose.ScError
    assert unsupported.code == "ERR_ARGUMENT"
    assert unsupported.hints

    invalid_filter = sc_compose.extract_variables("{}", "{}", include=["bad/name"])
    assert type(invalid_filter) is sc_compose.ScError
    assert invalid_filter.code == "ERR_ARGUMENT"
    assert invalid_filter.hints


def test_json_extraction_matches_realistic_atm_fixture() -> None:
    template, rendered = json_fixture_pair("json-atm-payload")
    report = sc_compose.extract_variables(template, rendered, format="json")

    assert report.values == {
        "action_name": "execute the assigned task",
        "description": "H.2 JSON extraction core",
        "message_id": "01KZ2BV5Z6VCRQYDQWYSAZA8GB",
        "sender": TEAM_LEAD_SENDER,
    }

    action = next(
        occurrence
        for occurrence in report.occurrences
        if occurrence.variable == "action_name"
    )
    assert [(segment.kind, segment.name, segment.ordinal) for segment in action.path] == [
        ("object_key", "actions", None),
        ("array_index", "0", 0),
        ("object_key", "action", None),
    ]


@pytest.mark.parametrize("field", ["include", "exclude"])
def test_extract_filter_invalid_entry_names_its_field(field: str) -> None:
    raised = sc_compose.extract_variables("hello", "hello", format="raw", **{field: [42]})
    assert type(raised) is sc_compose.ScError
    assert raised.code == "ERR_ARGUMENT"
    assert raised.message == f"argument `{field}` must be strings or VariableName instances; got int"
    assert "required_variables" not in raised.message


def test_required_variable_invalid_entry_keeps_its_message() -> None:
    error = expect_error(
        sc_compose.PassConfig.create(1, required_variables=[42]), "ERR_ARGUMENT"
    )
    assert error.message == (
        "argument `required_variables` must be strings or VariableName instances; got int"
    )


def test_yaml_extraction_matches_realistic_atm_fixture_and_skips_frontmatter() -> None:
    template = """---
required_variables:
  - message_id
---
message_id: "{{ message_id }}"
actions:
  - action: "{{ action_name }}"
    enabled: true
"""
    rendered = """message_id: "01KZ2H7JBMK3850VYC637AN4XJ"
actions:
  - action: "execute the assigned task"
    enabled: true
"""
    report = sc_compose.extract_variables(template, rendered, format="yaml")

    assert report.values == {
        "action_name": "execute the assigned task",
        "message_id": "01KZ2H7JBMK3850VYC637AN4XJ",
    }
    action = next(
        occurrence
        for occurrence in report.occurrences
        if occurrence.variable == "action_name"
    )
    assert action.source.kind == "string_scalar"
    assert [(segment.kind, segment.name, segment.ordinal) for segment in action.path] == [
        ("mapping_key", "actions", None),
        ("sequence_index", "0", 0),
        ("mapping_key", "action", None),
    ]


def test_toml_extraction_matches_cargo_config_and_array_of_table_paths() -> None:
    template = """---
required_variables:
  - package_name
---
[package]
name = "{{ package_name }}"
version = "{{ version }}"

[[bin]]
name = "{{ first_bin }}"
path = "src/main.rs"

[[bin]]
name = "{{ second_bin }}"
path = "src/bin/second.rs"
"""
    rendered = """[package]
name = "example-app"
version = "1.2.3"

[[bin]]
name = "example-app"
path = "src/main.rs"

[[bin]]
name = "example-tool"
path = "src/bin/second.rs"
"""
    report = sc_compose.extract_variables(template, rendered, format="toml")

    assert report.values == {
        "first_bin": "example-app",
        "package_name": "example-app",
        "second_bin": "example-tool",
        "version": "1.2.3",
    }
    second = next(
        occurrence
        for occurrence in report.occurrences
        if occurrence.variable == "second_bin"
    )
    assert second.source.kind == "string_value"
    assert [(segment.kind, segment.name, segment.ordinal) for segment in second.path] == [
        ("table_key", "bin", None),
        ("array_index", "1", 1),
        ("table_key", "name", None),
    ]


def test_toml_extraction_rejects_oversized_input_with_stable_code() -> None:
    large_value = "x" * 1_048_577
    rendered = f'value = "{large_value}"\n'
    caught = sc_compose.extract_variables(
        'value = "{{ value }}"\n', rendered, format="toml"
    )
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "EXTRACT"
    assert caught.code == "ERR_EXTRACT_INPUT_LIMIT"


@pytest.mark.parametrize(
    ("format", "template", "rendered"),
    [
        (
            "json",
            '{"value": "{{ value }}"}',
            '{"value": "' + "x" * 1_048_577 + '"}',
        ),
        (
            "yaml",
            'value: "{{ value }}"\n',
            'value: "' + "x" * 1_048_577 + '"\n',
        ),
        (
            "xml",
            "<root><value>{{ value }}</value></root>",
            "<root><value>" + "x" * 1_048_577 + "</value></root>",
        ),
    ],
    ids=["json", "yaml", "xml"],
)
def test_json_yaml_and_xml_extraction_limits_reach_python(
    format: str, template: str, rendered: str
) -> None:
    caught = sc_compose.extract_variables(template, rendered, format=format)
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "EXTRACT"
    assert caught.code == "ERR_EXTRACT_INPUT_LIMIT"

def fixture_pair(name: str) -> tuple[str, str]:
    template = (FIXTURE_ROOT / f"{name}.xml.j2").read_text(encoding="utf-8")
    rendered = (FIXTURE_ROOT / f"{name}.xml").read_text(encoding="utf-8")
    return template, rendered


def json_fixture_pair(name: str) -> tuple[str, str]:
    template = (FIXTURE_ROOT / f"{name}.json.j2").read_text(encoding="utf-8")
    rendered = (FIXTURE_ROOT / f"{name}.json").read_text(encoding="utf-8").replace(
        "__TEAM_LEAD_SENDER__", TEAM_LEAD_SENDER
    )
    return template, rendered


def test_extraction_matches_shared_rust_fixture_contract() -> None:
    template, rendered = fixture_pair("attributes")
    attributes = sc_compose.extract_variables(template, rendered)
    assert attributes.values == {"id": "42", "name": "Ada"}
    assert [occurrence.variable for occurrence in attributes.occurrences] == [
        "id",
        "name",
    ]
    assert attributes.occurrences[0].source.kind == "attribute"
    assert attributes.occurrences[1].source.kind == "text_node"
    assert attributes.confidence > 0.99

    template, rendered = fixture_pair("repeated-siblings")
    repeated = sc_compose.extract_variables(template, rendered)
    assert repeated.values == {"first": "A", "second": "B"}
    assert repeated.occurrences[1].path[1].kind == "element"
    assert repeated.occurrences[1].path[1].name == "item"
    assert repeated.occurrences[1].path[1].ordinal == 1
    assert repeated.confidence == pytest.approx(0.6)
    assert [diagnostic.code for diagnostic in repeated.diagnostics] == [
        "WARN_EXTRACT_LOW_CONFIDENCE"
    ]

    template, rendered = fixture_pair("entities-whitespace-empty")
    entities = sc_compose.extract_variables(template, rendered)
    assert entities.values == {"empty": "", "value": "A & B"}
    assert entities.confidence > 0.75


def test_extraction_error_categories_preserve_exception_mapping_and_detail() -> None:
    malformed_template, malformed_rendered = fixture_pair("malformed")
    malformed = sc_compose.extract_variables(malformed_template, malformed_rendered)
    assert type(malformed) is sc_compose.ScError
    assert malformed.class_name == "EXTRACT"
    assert malformed.code == "ERR_EXTRACT_MALFORMED"
    assert malformed.details["extraction"]["kind"] == "malformed"
    assert malformed.hints

    invalid = sc_compose.extract_variables("", "<x />")
    assert type(invalid) is sc_compose.ScError
    assert invalid.code == "ERR_ARGUMENT"
    assert "extraction" not in invalid.details
    assert invalid.hints


def test_extraction_reports_missing_occurrence_warning() -> None:
    template, rendered = fixture_pair("missing-occurrence")
    report = sc_compose.extract_variables(template, rendered)

    assert report.values == {}
    not_observed = [
        diagnostic
        for diagnostic in report.diagnostics
        if diagnostic.code == "WARN_EXTRACT_NOT_OBSERVED"
    ]
    assert len(not_observed) == 1
    assert not_observed[0].kind == "not_observed"


def test_extraction_corpus_covers_comments_static_text_and_conflicting_occurrences() -> None:
    template, rendered = fixture_pair("declaration-comments")
    comments = sc_compose.extract_variables(template, rendered)
    assert comments.values == {"value": "Ada"}
    assert comments.diagnostics == []

    template, rendered = fixture_pair("static-prefix-suffix")
    static = sc_compose.extract_variables(template, rendered)
    assert static.values == {"name": "Ada"}

    template, rendered = fixture_pair("same-variable-conflicting-occurrences")
    conflicting = sc_compose.extract_variables(template, rendered)
    assert conflicting.values == {}
    assert [diagnostic.code for diagnostic in conflicting.diagnostics] == [
        "WARN_EXTRACT_LOW_CONFIDENCE",
        "ERR_EXTRACT_AMBIGUOUS",
    ]


def test_xml_dirty_prefix_recovery_reaches_python_with_span_detail() -> None:
    template, rendered = fixture_pair("xml-dirty-prefix")
    report = sc_compose.extract_variables(template, rendered)

    assert report.values == {"value": "Ada"}
    warning = next(
        diagnostic
        for diagnostic in report.diagnostics
        if diagnostic.code == "WARN_EXTRACT_DIRTY_PREFIX_STRIPPED"
    )


def test_xml_dirty_prefix_and_block_content_are_composable() -> None:
    template, rendered = fixture_pair("xml-dirty-prefix-blocks")
    report = sc_compose.extract_variables(template, rendered)

    assert report.values == {
        "content": "<code>Ada</code> and <message>accepted</message>"
    }


@pytest.mark.parametrize(
    ("fixture", "code"),
    [
        ("xml-dirty-prefix-multiple-root", "ERR_EXTRACT_MALFORMED"),
        ("xml-dirty-prefix-malformed-suffix", "ERR_EXTRACT_MALFORMED"),
        ("xml-dirty-prefix-unterminated-comment", "ERR_EXTRACT_MALFORMED"),
        ("xml-dirty-prefix-unterminated-pi", "ERR_EXTRACT_MALFORMED"),
        ("xml-dirty-prefix-ambiguous", "ERR_EXTRACT_MALFORMED"),
        ("xml-dirty-prefix-post-root", "ERR_EXTRACT_MALFORMED"),
        ("xml-dirty-prefix-doctype", "ERR_EXTRACT_UNSUPPORTED"),
    ],
)
def test_xml_dirty_prefix_rejection_corpus_reaches_python(
    fixture: str, code: str
) -> None:
    template, rendered = fixture_pair(fixture)
    caught = sc_compose.extract_variables(template, rendered)
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "EXTRACT"

    assert caught.code == code


@pytest.mark.parametrize(
    ("fixture", "code"),
    [
        ("unsupported-filter", "ERR_EXTRACT_TEMPLATE_UNSUPPORTED"),
        ("namespace", "ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED"),
        ("ambiguous-adjacent", "ERR_EXTRACT_AMBIGUOUS"),
    ],
)
def test_extraction_corpus_failures_are_stable(fixture: str, code: str) -> None:
    template, rendered = fixture_pair(fixture)
    caught = sc_compose.extract_variables(template, rendered)
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "EXTRACT"

    assert caught.code == code
    assert caught.hints


def test_xml_block_dynamic_element_names_are_rejected() -> None:
    template, rendered = fixture_pair("xml-block-dynamic-name")

    caught = sc_compose.extract_variables(template, rendered)
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "EXTRACT"

    assert caught.code == "ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME"


def test_repr_surface_is_informative(tmp_path: Path) -> None:
    mode = sc_compose.ComposeMode.profile(sc_compose.ProfileKind.AGENT, "reviewer")
    policy = sc_compose.ComposePolicy.create(
        strict_undeclared_variables=True,
        unknown_variable_policy=sc_compose.UnknownVariablePolicy.ERROR,
        max_include_depth=7,
        allowed_roots=[tmp_path],
    )
    request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=mode,
        vars_input={"name": "world"},
        guidance_block="use the guide",
        user_prompt="render this",
        policy=policy,
        runtime=sc_compose.RuntimeKind.CLAUDE,
    )

    mode_repr = repr(mode)
    policy_repr = repr(policy)
    request_repr = repr(request)

    assert mode_repr == "ComposeMode.profile(kind='agent', name='reviewer')"
    assert "ComposePolicy.create(" in policy_repr
    assert "unknown_variable_policy='error'" in policy_repr
    assert "allowed_roots=[" in policy_repr
    assert "resolver_policy=ResolverPolicy(" in policy_repr
    assert "passes=0" in policy_repr
    assert "ComposeRequest.create(" in request_repr
    assert "mode=ComposeMode.profile(kind='agent', name='reviewer')" in request_repr
    assert "runtime='claude'" in request_repr
    assert "vars_input=1" in request_repr
    assert "guidance_block=True" in request_repr
    assert "user_prompt=True" in request_repr
    assert "policy=ComposePolicy.create(" in request_repr


def test_compose_policy_repr_uses_python_path_escaping(tmp_path: Path) -> None:
    allowed_root = tmp_path / "zero-width-\u200b"
    allowed_root.mkdir()
    policy = sc_compose.ComposePolicy.create(allowed_roots=[allowed_root])

    assert f"allowed_roots=[{str(allowed_root)!r}]" in repr(policy)


def test_py_compose_file_enforces_unbound_variable_policy(tmp_path: Path) -> None:
    write(
        tmp_path / "probe.xml.j2",
        "<probe><bound>{{ bound_var }}</bound><missing>{{ unbound_var }}</missing></probe>\n",
    )

    def request(policy: sc_compose.ComposePolicy) -> sc_compose.ComposeRequest:
        return make_file_request(
            tmp_path,
            "probe.xml.j2",
            vars_input={"bound_var": "present"},
            policy=policy,
        )

    caught = sc_compose.compose_file(
        request(
            sc_compose.ComposePolicy.create(
                unknown_variable_policy=sc_compose.UnknownVariablePolicy.IGNORE,
                unbound_variable_policy=sc_compose.UnknownVariablePolicy.ERROR,
            )
        )
    )
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "VALIDATION"
    assert caught.code == sc_compose.DiagnosticCode.ERR_VAL_UNBOUND_VARIABLE

    warned = sc_compose.compose_file(
        request(
            sc_compose.ComposePolicy.create(
                unbound_variable_policy=sc_compose.UnknownVariablePolicy.WARN,
            )
        )
    )
    assert warned.rendered_text == "<probe><bound>present</bound><missing></missing></probe>\n"
    assert sum(
        diagnostic.code == sc_compose.DiagnosticCode.ERR_VAL_UNBOUND_VARIABLE
        for diagnostic in warned.warnings
    ) == 1

    ignored = sc_compose.compose_file(
        request(
            sc_compose.ComposePolicy.create(
                unbound_variable_policy=sc_compose.UnknownVariablePolicy.IGNORE,
            )
        )
    )
    assert ignored.rendered_text == warned.rendered_text
    assert not any(
        diagnostic.code == sc_compose.DiagnosticCode.ERR_VAL_UNBOUND_VARIABLE
        for diagnostic in ignored.warnings
    )


def test_non_reporting_surface_smoke(tmp_path: Path) -> None:
    write(
        tmp_path / "template.md.j2",
        """
        ---
        required_variables:
          - name
        defaults:
          role: reviewer
        ---
        hello {{ name }} from {{ role }}
        """,
    )
    write(tmp_path / "partials" / "child.md", "child line\n")
    write(tmp_path / "include-root.md.j2", "top\n@<partials/child.md>\n")
    write(tmp_path / ".claude" / "agents" / "reviewer.md", "agent body\n")
    write(tmp_path / "raw.md.j2", "hello {{ name }}\n")

    request = make_file_request(
        tmp_path,
        "template.md.j2",
        vars_input={"name": "world"},
        policy=sc_compose.ComposePolicy.create(
            unknown_variable_policy=sc_compose.UnknownVariablePolicy.IGNORE
        ),
    )

    result = sc_compose.compose(request)
    assert isinstance(result, sc_compose.ComposeResult)
    assert "hello world" in result.rendered_text
    assert "reviewer" in result.rendered_text
    assert result.resolve_result.resolved_path.endswith("template.md.j2")
    assert isinstance(result.warnings, list)

    result_alias = sc_compose.compose_file(request)
    assert result_alias.rendered_text == result.rendered_text

    report = sc_compose.validate(request)
    assert isinstance(report, sc_compose.ValidationReport)
    assert report.ok is True
    assert report.check_state is None

    resolved = sc_compose.resolve_template_path(request)
    assert isinstance(resolved, sc_compose.ResolveResult)
    assert resolved.resolved_path.endswith("template.md.j2")

    profile_request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=sc_compose.ComposeMode.profile(
            sc_compose.ProfileKind.AGENT, "reviewer"
        ),
        runtime=sc_compose.RuntimeKind.CLAUDE,
    )
    profile_resolved = sc_compose.resolve_profile(profile_request)
    assert profile_resolved.resolved_path.endswith("reviewer.md")

    assert sc_compose.render_template("hi {{ name }}", {"name": "dev"}) == "hi dev"

    recursive_template = (
        "{% for group in groups %}"
        "{{ group.name }}:"
        "{% for row in group.rows %}"
        "[{% for value in row %}{{ value }}{% if not loop.last %},{% endif %}{% endfor %}]"
        "{% endfor %};"
        "{% endfor %}"
    )
    recursive_context = {
        "groups": [
            {"name": "one", "rows": [["a", "b"], ["c"]]},
            {"name": "two", "rows": [[]]},
        ]
    }
    assert (
        sc_compose.render_template(recursive_template, recursive_context)
        == "one:[a,b][c];two:[];"
    )

    loaded = sc_compose.LoadedTemplateRequest.create(
        template_name="page.j2",
        template_text='{% include "partials/greeting.j2" %}',
        context={"name": "wheel"},
        supporting_templates=[
            sc_compose.NamedTemplateAsset.create(
                "partials/greeting.j2", "hello {{ name }}"
            )
        ],
    )
    artifact = sc_compose.render_loaded_template(loaded)
    assert isinstance(artifact, sc_compose.RenderedArtifact)
    assert artifact.rendered == "hello wheel"

    parsed = sc_compose.parse_template_document(
        "---\nrequired_variables:\n  - name\n---\nhello {{ name }}\n"
    )
    assert isinstance(parsed, sc_compose.ParsedTemplate)
    assert parsed.frontmatter is not None
    assert [str(name) for name in parsed.frontmatter.required_variables] == ["name"]
    assert parsed.frontmatter.pass_number == 1
    assert len(parsed.passes) == 1
    assert parsed.body == "hello {{ name }}\n"

    expanded = sc_compose.expand_includes(tmp_path / "include-root.md.j2", tmp_path)
    assert isinstance(expanded, sc_compose.ExpandedTemplate)
    assert expanded.text == "top\nchild line\n"

    init_result = sc_compose.frontmatter_init(tmp_path / "raw.md.j2", dry_run=True)
    assert isinstance(init_result, sc_compose.FrontmatterInitResult)
    assert [str(name) for name in init_result.discovered_variables] == ["name"]
    assert init_result.would_change is True

    workspace_result = sc_compose.init_workspace(tmp_path, dry_run=True)
    assert isinstance(workspace_result, sc_compose.InitResult)
    assert workspace_result.prompts_dir.endswith(".prompts")
    assert isinstance(workspace_result.recommendations, list)

    assert sc_compose.validate_input_value({"items": ["a", "b"]}) is None
    assert sc_compose.input_value_from_yaml("name: world\ncount: 2\n") == {
        "name": "world",
        "count": 2,
    }
    assert sc_compose.to_forward_slash(tmp_path / "partials" / "child.md").endswith(
        "partials/child.md"
    )

    renderer = sc_compose.Renderer.with_delimiters("[[", "]]")
    assert renderer.render("hello [[ name ]]", {"name": "python"}) == "hello python"
    assert renderer.render_named("inline", "hey [[ name ]]", {"name": "api"}) == "hey api"

    expect_error(sc_compose.Renderer.with_delimiters("", "]]"), "ERR_ARGUMENT")


def test_expanded_template_exposes_full_frontmatter_passes(tmp_path: Path) -> None:
    write(
        tmp_path / "stacked.md.j2",
        "---\n"
        "pass: 1\n"
        "metadata:\n"
        "  stage: outer\n"
        "---\n"
        "---\n"
        "pass: 2\n"
        "metadata:\n"
        "  stage: inner\n"
        "---\n"
        "body\n",
    )

    expanded = sc_compose.expand_includes(tmp_path / "stacked.md.j2", tmp_path)

    assert expanded.frontmatters[0][1] is not None
    assert expanded.frontmatters[0][1].metadata["stage"] == "outer"
    assert len(expanded.frontmatter_passes[0][1]) == 2
    assert expanded.frontmatter_passes[0][1][0].metadata["stage"] == "outer"
    assert expanded.frontmatter_passes[0][1][1].metadata["stage"] == "inner"

    tokens = sc_compose.discover_tokens("{{ name }} {{ report.title }}")
    assert [str(token) for token in tokens] == ["name", "report.title"]
    assert "TEMPLATE_NAME" in sc_compose.BUILTIN_VARIABLE_NAMES


def test_multi_pass_bindings_expose_d1_py_surface() -> None:
    parsed = sc_compose.parse_template_document(
        "---\n"
        "pass: 2\n"
        "required_variables:\n"
        "  - team\n"
        "---\n"
        "---\n"
        "metadata:\n"
        "  stage: final\n"
        "---\n"
        "{{ second }} {{{ first }}}\n"
    )

    assert parsed.frontmatter is not None
    assert parsed.frontmatter.pass_number == 2
    assert len(parsed.passes) == 2
    assert parsed.passes[0].pass_number == 2
    assert parsed.passes[1].pass_number == 1
    assert [str(name) for name in parsed.passes[0].required_variables] == ["team"]
    assert parsed.passes[1].metadata["stage"] == "final"

    config = sc_compose.PassConfig.create(
        0,
        required_variables=["team", sc_compose.VariableName.create("role")],
        defaults={"region": "west"},
        metadata={"labels": ["fast", "safe"], "rank": 2},
    )
    assert config.pass_number == 1
    assert [str(name) for name in config.required_variables] == ["team", "role"]
    assert config.defaults == {"region": "west"}
    assert config.metadata == {"labels": ["fast", "safe"], "rank": 2}

    triple = sc_compose.discover_tokens_with_brace_count(
        "{{{ outer }}} {{ inner }}", 3
    )
    assert [str(token) for token in triple] == ["outer"]

    per_pass = sc_compose.discover_all_pass_tokens(parsed)
    assert {pass_number: [str(token) for token in tokens] for pass_number, tokens in per_pass.items()} == {
        1: ["second"],
        2: ["first"],
    }


def test_d2_py_render_all_and_policy_passes_round_trip(tmp_path: Path) -> None:
    parsed = sc_compose.parse_template_document(
        "---\n"
        "pass: 2\n"
        "---\n"
        "---\n"
        "pass: 1\n"
        "---\n"
        "{{{ team }}} {{ task }}\n"
    )
    passes = [
        sc_compose.PassConfig.create(2, defaults={"team": "wyvern"}),
        sc_compose.PassConfig.create(1, defaults={"task": "test"}),
    ]
    policy = sc_compose.ComposePolicy.create(passes=passes, allowed_roots=[tmp_path])

    assert [pass_config.pass_number for pass_config in policy.passes] == [2, 1]
    assert "passes=2" in repr(policy)

    rendered = sc_compose.render_all(
        parsed,
        [
            (2, {"team": "wyvern"}),
            (1, {"task": "test"}),
        ],
    )
    assert rendered == "wyvern test"


def test_d2_py_render_all_applies_frontmatter_defaults_for_direct_callers() -> None:
    parsed = sc_compose.parse_template_document(
        "---\n"
        "pass: 2\n"
        "defaults:\n"
        "  team: wyvern\n"
        "---\n"
        "---\n"
        "pass: 1\n"
        "defaults:\n"
        "  task: test\n"
        "---\n"
        "{{{ team }}} {{ task }}\n"
    )

    rendered = sc_compose.render_all(parsed, [(2, {}), (1, {})])

    assert rendered == "wyvern test"


def test_d2_py_render_all_maps_context_shape_failures() -> None:
    parsed = sc_compose.parse_template_document(
        "---\npass: 2\n---\n---\npass: 1\n---\n{{{ team }}} {{ task }}\n"
    )

    count_error = sc_compose.render_all(parsed, [(2, {"team": "wyvern"})])
    assert type(count_error) is sc_compose.ScError
    assert count_error.code == sc_compose.DiagnosticCode.ERR_ARGUMENT

    pass_error = sc_compose.render_all(parsed, [(1, {"team": "wyvern"}), (2, {"task": "test"})])
    assert type(pass_error) is sc_compose.ScError
    assert pass_error.code == sc_compose.DiagnosticCode.ERR_ARGUMENT


def test_d2_py_compose_renders_stacked_headers_with_policy_passes(tmp_path: Path) -> None:
    write(
        tmp_path / "stacked.md.j2",
        "---\n"
        "pass: 2\n"
        "---\n"
        "---\n"
        "pass: 1\n"
        "---\n"
        "{{{ team }}} {{ task }}\n",
    )

    request = make_file_request(
        tmp_path,
        "stacked.md.j2",
        policy=sc_compose.ComposePolicy.create(
            passes=[
                sc_compose.PassConfig.create(2, defaults={"team": "wyvern"}),
                sc_compose.PassConfig.create(1, defaults={"task": "test"}),
            ]
        ),
    )

    result = sc_compose.compose(request)
    assert result.rendered_text == "wyvern test\n"


def test_d2_py_validate_catches_higher_pass_undeclared_tokens(tmp_path: Path) -> None:
    write(
        tmp_path / "stacked.md.j2",
        "---\n"
        "pass: 2\n"
        "---\n"
        "---\n"
        "pass: 1\n"
        "defaults:\n"
        "  task: test\n"
        "---\n"
        "{{{ missing_team }}} {{ task }}\n",
    )

    request = make_file_request(
        tmp_path,
        "stacked.md.j2",
        policy=sc_compose.ComposePolicy.create(strict_undeclared_variables=True),
    )

    report = sc_compose.validate(request)

    assert not report.ok
    assert any(diagnostic.code == sc_compose.DiagnosticCode.ERR_VAL_UNDECLARED_TOKEN for diagnostic in report.errors)


def test_i5_py_validate_scopes_loop_context_builtins(tmp_path: Path) -> None:
    write(
        tmp_path / "loop-context.md.j2",
        "---\n"
        "defaults:\n"
        "  items: [one, two]\n"
        "---\n"
        "{% for item in items %}"
        "{{ loop }} {{ loop.index }} {{ loop.index0 }} "
        "{{ loop.revindex }} {{ loop.revindex0 }} {{ loop.first }} "
        "{{ loop.last }} {{ loop.length }} {{ loop.depth }} "
        "{{ loop.depth0 }} {{ loop.cycle(\"odd\", \"even\") }}:{{ item }}"
        "{% endfor %}\n",
    )

    request = make_file_request(
        tmp_path,
        "loop-context.md.j2",
        policy=sc_compose.ComposePolicy.create(strict_undeclared_variables=True),
    )
    report = sc_compose.validate(request)
    assert report.ok, report

    write(
        tmp_path / "loop-context-boundary.md.j2",
        "---\n"
        "defaults:\n"
        "  items: [one]\n"
        "---\n"
        "outside={{ loop.last }}\n"
        "{% for item in items %}inside={{ loop.anything }}{% endfor %}\n",
    )
    boundary_report = sc_compose.validate(
        make_file_request(
            tmp_path,
            "loop-context-boundary.md.j2",
            policy=sc_compose.ComposePolicy.create(strict_undeclared_variables=True),
        )
    )
    assert not boundary_report.ok
    assert sum(diagnostic.code == sc_compose.DiagnosticCode.ERR_VAL_UNDECLARED_TOKEN for diagnostic in boundary_report.errors) == 2


def test_d3_py_python_surface_remains_library_only() -> None:
    assert not hasattr(sc_compose, "parse_pass_inputs")
    assert not hasattr(sc_compose, "filtered_args_for_clap")
    assert not hasattr(sc_compose, "run_template_init")


def test_d4_py_verify_reports_clean_and_builtin_override(tmp_path: Path) -> None:
    write(tmp_path / "verify.md.j2", "Date={{ RENDER_DATE }}\nStamp={{ RENDER_TIMESTAMP }}\n")
    write(tmp_path / "deployed.md", "Date=2026-01-01\nStamp=2026-01-01T00:00:00Z")

    request = make_file_request(
        tmp_path,
        "verify.md.j2",
        vars_input={
            "RENDER_DATE": "2026-01-01",
            "RENDER_TIMESTAMP": "2026-01-01T00:00:00Z",
        },
    )

    result = sc_compose.verify(request, tmp_path / "deployed.md")
    assert isinstance(result, sc_compose.VerifyResult)
    assert result.clean is True
    assert result.diff is None
    assert result.resolved_template_path.endswith("verify.md.j2")
    assert result.deployed_path.endswith("deployed.md")
    assert result.rendered_text == "Date=2026-01-01\nStamp=2026-01-01T00:00:00Z\n"
    assert result.deployed_text == "Date=2026-01-01\nStamp=2026-01-01T00:00:00Z"
    assert "clean=True" in repr(result)


def test_d4_py_verify_rejects_non_pathlike_deployed_path(tmp_path: Path) -> None:
    write(tmp_path / "verify.md.j2", "hello {{ name }}\n")
    request = make_file_request(tmp_path, "verify.md.j2", vars_input={"name": "world"})

    path_error = sc_compose.verify(request, 3)
    assert type(path_error) is sc_compose.ScError
    assert path_error.code == "ERR_ARGUMENT"
    assert path_error.message == "argument `deployed_path` must be a path-like value; got int"


def test_d4_py_verify_reports_drift_and_diff(tmp_path: Path) -> None:
    write(tmp_path / "verify.md.j2", "hello {{ name }}\n")
    write(tmp_path / "deployed.md", "hello drifted")

    request = make_file_request(tmp_path, "verify.md.j2", vars_input={"name": "world"})

    result = sc_compose.verify(request, tmp_path / "deployed.md")
    assert result.clean is False
    assert result.diff is not None
    assert "--- " in result.diff
    assert "+++ " in result.diff
    assert "-hello drifted" in result.diff
    assert "+hello world" in result.diff


def test_d4_py_verify_missing_deployed_file_maps_existing_error(tmp_path: Path) -> None:
    write(tmp_path / "verify.md.j2", "hello {{ name }}\n")

    request = make_file_request(tmp_path, "verify.md.j2", vars_input={"name": "world"})

    exc_info = sc_compose.verify(request, tmp_path / "missing.md")
    assert type(exc_info) is sc_compose.ScError

    assert exc_info.code == sc_compose.DiagnosticCode.ERR_IO
    assert exc_info.cause[0]["kind"] == "NotFound"
    assert exc_info.cause[0]["message"]


def test_headerless_templates_keep_phase_c_behavior() -> None:
    parsed = sc_compose.parse_template_document("hello")

    assert parsed.frontmatter is None
    assert parsed.passes == []


@pytest.mark.parametrize(
    ("factory", "expected_class", "expected_code"),
    [
        (
            lambda root: sc_compose.render_template("{% if true %}", {}),
            "RENDER",
            "ERR_RENDER_TEMPLATE",
        ),
        (
            lambda root: sc_compose.resolve_template_path(
                make_file_request(root, "missing.md.j2")
            ),
            "RESOLVE",
            sc_compose.DiagnosticCode.ERR_RESOLVE_NOT_FOUND,
        ),
        (
            lambda root: sc_compose.expand_includes(root / "missing-include.md.j2", root),
            "INCLUDE",
            sc_compose.DiagnosticCode.ERR_INCLUDE_NOT_FOUND,
        ),
        (
            lambda root: sc_compose.input_value_from_yaml("[1"),
            "CONFIG",
            sc_compose.DiagnosticCode.ERR_CONFIG_PARSE,
        ),
    ],
)
def test_exception_surface_exposes_message_and_code(
    tmp_path: Path,
    factory,
    expected_class: str,
    expected_code: str | None,
) -> None:
    write(tmp_path / "missing-include.md.j2", "@<missing.md>\n")

    exc_info = factory(tmp_path)
    assert type(exc_info) is sc_compose.ScError
    assert exc_info.class_name == expected_class

    error = exc_info
    assert isinstance(error.message, str)
    assert error.message
    assert error.code == expected_code


def test_python_binding_keeps_non_strict_render_default() -> None:
    assert sc_compose.ComposePolicy.create().strict_undeclared_variables is False
    assert sc_compose.render_template("hello {{ missing_value }}", {}) == "hello "


def test_compose_rejects_malformed_json_output_like_the_cli(tmp_path: Path) -> None:
    write(tmp_path / "payload.json.j2", '{"a": {{ a }}, }')
    request = make_file_request(tmp_path, "payload.json.j2", vars_input={"a": 1})

    for render in (sc_compose.compose, sc_compose.compose_file):
        error = render(request)
        assert type(error) is sc_compose.ScError
        assert error.class_name == "VALIDATION"
        assert error.code == "ERR_RENDER_JSON_MALFORMED"

    write(tmp_path / "ok.json.j2", '{"a": {{ a }}}')
    ok = sc_compose.compose(make_file_request(tmp_path, "ok.json.j2", vars_input={"a": 1}))
    assert ok.rendered_text == '{"a": 1}'

    write(tmp_path / "notes.md.j2", '{"a": {{ a }}, }')
    text = sc_compose.compose(make_file_request(tmp_path, "notes.md.j2", vars_input={"a": 1}))
    assert text.rendered_text == '{"a": 1, }'


def test_render_loaded_template_rejects_malformed_json_output() -> None:
    request = sc_compose.LoadedTemplateRequest.create(
        template_name="payload.json.j2",
        template_text='{"a": {{ a }}, }',
        context={"a": 1},
    )

    error = sc_compose.render_loaded_template(request)
    assert type(error) is sc_compose.ScError
    assert error.class_name == "RENDER"
    assert error.code == "ERR_RENDER_JSON_MALFORMED"


def test_checked_wheel_render_keeps_schema_less_text_bytes(tmp_path: Path) -> None:
    source = "hello {{ name }}!\n"
    write(tmp_path / "greeting.txt.j2", source)
    request = make_file_request(tmp_path, "greeting.txt.j2", vars_input={"name": "wheel"})
    for render in (sc_compose.compose, sc_compose.compose_file):
        assert render(request).rendered_text.encode("utf-8") == b"hello wheel!\n"
    loaded = sc_compose.LoadedTemplateRequest.create(
        template_name="greeting.txt.j2", template_text=source, context={"name": "wheel"}
    )
    assert sc_compose.render_loaded_template(loaded).rendered.encode("utf-8") == b"hello wheel!"


def test_render_loaded_template_accepts_complete_json() -> None:
    request = sc_compose.LoadedTemplateRequest.create(
        template_name="payload.json.j2", template_text='{"a": {{ a }}}', context={"a": 1}
    )
    assert sc_compose.render_loaded_template(request).rendered == '{"a": 1}'


def test_schema_less_boolean_values_keep_lowercase(tmp_path: Path) -> None:
    source = '{{ true }} {{ 1 == 1 }} {{ x is defined }} {{ [true,false] }} {{ {"a": true} }}'
    write(tmp_path / "boolean.md.j2", source)
    for variables, expected in (
        ({}, 'true true false [true, false] {"a": true}'),
        ({"x": 1}, 'true true true [true, false] {"a": true}'),
    ):
        request = make_file_request(tmp_path, "boolean.md.j2", vars_input=variables)
        for render in (sc_compose.compose, sc_compose.compose_file):
            assert render(request).rendered_text == expected
        loaded = sc_compose.LoadedTemplateRequest.create(
            template_name="boolean.md.j2", template_text=source, context=variables
        )
        assert sc_compose.render_loaded_template(loaded).rendered == expected


@pytest.mark.parametrize("number", [2**63, 2**64 - 1, -7, 1.25, 1.0, -0.0])
def test_python_json_values_preserve_types(number: int | float) -> None:
    values = {"number": number, "text": "café 雪", "nested": [True, None, number]}
    config = sc_compose.PassConfig.create(1, defaults={"payload": values}, metadata=values)
    for converted in (config.defaults["payload"], config.metadata):
        assert converted == values
        assert type(converted["number"]) is type(number)
        assert repr(converted["number"]) == repr(number)
        assert type(converted["nested"][2]) is type(number)
    assert sc_compose.render_template("{{ number }}", {"number": number}) == str(number).lower()


@pytest.mark.parametrize("name", ["line\nnext", "tab\titem", "single'quote", "nul\x00end"])
def test_profile_repr_uses_python_string_escaping(tmp_path: Path, name: str) -> None:
    mode = sc_compose.ComposeMode.profile(sc_compose.ProfileKind.AGENT, name)
    expected = f"ComposeMode.profile(kind='agent', name={name!r})"
    assert repr(mode) == expected
    request = sc_compose.ComposeRequest.create(root=tmp_path, mode=mode)
    assert f"mode={expected}" in repr(request)


@pytest.mark.parametrize("literal", ["18446744073709551616", "-9223372036854775809"])
def test_load_var_file_yaml_out_of_range_integer_has_the_varfile_code(tmp_path: Path, literal: str) -> None:
    variables = tmp_path / "variables.yaml"
    variables.write_text(f"v: {literal}\n", encoding="utf-8")
    caught = sc_compose.load_var_file(variables)
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "CONFIG"
    assert caught.code == "ERR_CONFIG_VARFILE"


def test_load_var_file_top_level_array_carries_the_catalog_hint(tmp_path: Path) -> None:
    variables = tmp_path / "top.json"
    variables.write_text("[1]", encoding="utf-8")
    caught = sc_compose.load_var_file(variables)
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "CONFIG"
    assert "Correct the var-file as the message describes." in caught.hints


def test_escape_and_malformed_json_errors_carry_their_catalog_hint(tmp_path: Path) -> None:
    root = tmp_path / "work"
    root.mkdir()
    (tmp_path / "outside.md").write_text("x", encoding="utf-8")
    (root / "t.md.j2").write_text("@<../outside.md>\n", encoding="utf-8")
    include_escape = sc_compose.compose(make_file_request(root, "t.md.j2"))
    assert type(include_escape) is sc_compose.ScError
    assert include_escape.class_name == "INCLUDE"
    assert include_escape.code == "ERR_INCLUDE_ESCAPE"
    assert include_escape.hints

    resolve_escape = sc_compose.compose(make_file_request(root, "../outside.md"))
    assert type(resolve_escape) is sc_compose.ScError
    assert resolve_escape.class_name == "RESOLVE"
    assert resolve_escape.code == "ERR_RESOLVE_ESCAPE"
    assert resolve_escape.hints

    request = sc_compose.LoadedTemplateRequest.create(
        template_name="payload.json.j2", template_text='{"a": {{ a }}, }', context={"a": 1}
    )
    malformed = sc_compose.render_loaded_template(request)
    assert type(malformed) is sc_compose.ScError
    assert malformed.class_name == "RENDER"
    assert malformed.code == "ERR_RENDER_JSON_MALFORMED"
    assert "Fix the template or its variables so the rendered output is valid JSON." in malformed.hints


@pytest.mark.parametrize("text", ["a: &x 18446744073709551616\nb: *x\n", "18446744073709551616: x\n"])
def test_load_var_file_yaml_anchor_and_key_out_of_range_integers(tmp_path: Path, text: str) -> None:
    variables = tmp_path / "variables.yaml"
    variables.write_text(text, encoding="utf-8")
    caught = sc_compose.load_var_file(variables)
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "CONFIG"
    assert caught.code == "ERR_CONFIG_VARFILE"


def test_undeclared_token_in_an_included_file_is_reported_at_that_file(tmp_path: Path) -> None:
    (tmp_path / "t.md").write_text("hi\n@<a.md>\n", encoding="utf-8")
    (tmp_path / "a.md").write_text("x\n{{ q.r }}\n", encoding="utf-8")
    request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=sc_compose.ComposeMode.file("t.md"),
        policy=sc_compose.ComposePolicy.create(strict_undeclared_variables=True),
    )
    report = sc_compose.validate(request)
    token = next(d for d in report.errors if d.code == "ERR_VAL_UNDECLARED_TOKEN")
    assert Path(token.path).name == "a.md"
    assert token.line == 2
    assert [Path(p).name for p in token.include_chain] == ["t.md", "a.md"]


@pytest.mark.parametrize(
    "text",
    [
        "x: 0x10000000000000000\n",
        "x: 0o3777777777777777777777\n",
        "x: !!int 18446744073709551616\n",
    ],
)
def test_load_var_file_yaml_radix_and_tagged_out_of_range_integers(tmp_path: Path, text: str) -> None:
    variables = tmp_path / "variables.yaml"
    variables.write_text(text, encoding="utf-8")
    caught = sc_compose.load_var_file(variables)
    assert type(caught) is sc_compose.ScError
    assert caught.class_name == "CONFIG"
    assert caught.code == "ERR_CONFIG_VARFILE"
    variables.write_text("x: 0xFFFFFFFFFFFFFFFF\n", encoding="utf-8")
    assert sc_compose.load_var_file(variables) == {"x": 18446744073709551615}


@pytest.mark.parametrize("name", ["a b", ""])
def test_invalid_variable_name_message_is_not_repeated_and_is_a_validation_argument_error(name: str) -> None:
    error = expect_error(
        sc_compose.ComposeRequest.create(
            root=".", mode=sc_compose.ComposeMode.file("m.md"), vars_input={name: 1}
        ),
        "ERR_ARGUMENT",
    )
    assert error.message == (
        "argument `variable name` must be a non-empty name containing only ASCII "
        f"letters, digits, '.', '_' or '-'; got {name}"
    )
    assert error.message.count("argument `variable name`") == 1


@pytest.mark.parametrize(
    "digits",
    [
        "170141183460469231731687303715884105727",
        "170141183460469231731687303715884105728",
        "340282366920938463463374607431768211456",
        "1234567890123456789012345678901234567890",
    ],
)
def test_load_var_file_integer_literal_outside_i64_u64_is_varfile_error(
    tmp_path: Path, digits: str
) -> None:
    for name, text in (("big.json", '{"n": %s}' % digits), ("big.yaml", "n: %s\n" % digits)):
        path = tmp_path / name
        path.write_text(text, encoding="utf-8")
        caught = sc_compose.load_var_file(path)
        assert type(caught) is sc_compose.ScError
        assert caught.code == "ERR_CONFIG_VARFILE", name


def test_scerror_hints_preserve_copy_isolation() -> None:
    error = expect_error(sc_compose.render_template(object(), {}), "ERR_ARGUMENT")
    assert type(error) is sc_compose.ScError
    expected = list(error.hints)
    assert expected
    returned_hints = error.hints
    returned_hints.append("returned-list mutation")
    assert error.hints == expected
    another_copy = error.hints
    another_copy.clear()
    assert error.hints == expected


def test_compose_reports_escaped_markup_warning(tmp_path: Path) -> None:
    write(tmp_path / "markup.html.j2", "<p>{{ value }}</p>")
    request = make_file_request(tmp_path, "markup.html.j2", vars_input={"value": "<b>x</b>"})
    result = sc_compose.compose(request)
    assert result.rendered_text == "<p>&lt;b&gt;x&lt;/b&gt;</p>"
    warnings = [item for item in result.warnings if item.code == "WARN_RENDER_ESCAPED_MARKUP"]
    assert len(warnings) == 1
    assert warnings[0].message == "`value` contains markup and was escaped"
    assert warnings[0].line == 1
    assert warnings[0].column == 7
