"""Non-None defaults accept omission, the declared value, and explicit None."""

from __future__ import annotations

import json
import os
from pathlib import Path
import sys
import textwrap

import pytest
import sc_compose
from _errors import canonical, expect_error

from _cli import run_with_failure_output


def _variants(name: str, default):
    return ({}, {name: default}, {name: None})


def _request(root: Path, name: str = "template.j2"):
    return sc_compose.ComposeRequest.create(root, sc_compose.ComposeMode.file(name))


def test_multi_pass_empty_default_preserves_single_pass_fallback(tmp_path: Path) -> None:
    (tmp_path / "template.j2").write_text("hello", encoding="utf-8")
    results = [sc_compose.compose_multi_pass(_request(tmp_path), **options)
               for options in _variants("passes", ())]
    assert [result.rendered_text for result in results] == ["hello"] * 3
    assert [[warning.code for warning in result.warnings] for result in results] == [
        ["WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK"]
    ] * 3


def test_validate_default_does_not_check_rendered_json(tmp_path: Path) -> None:
    (tmp_path / "invalid.json.j2").write_text("not JSON", encoding="utf-8")
    results = [sc_compose.validate(_request(tmp_path, "invalid.json.j2"), **options)
               for options in _variants("check_render", False)]
    assert [(result.ok, result.check_state, [error.code for error in result.errors])
            for result in results] == [(True, None, [])] * 3
    checked = sc_compose.validate(_request(tmp_path, "invalid.json.j2"), check_render=True)
    assert checked.ok is False
    assert checked.check_state is not None


def test_verify_empty_builtin_default_preserves_deployed_comparison(tmp_path: Path) -> None:
    (tmp_path / "template.j2").write_text("deployed", encoding="utf-8")
    deployed = tmp_path / "deployed.txt"
    deployed.write_text("deployed", encoding="utf-8")
    results = [sc_compose.verify(_request(tmp_path), deployed, **options)
               for options in _variants("builtin_vars", ())]
    assert [(result.clean, result.rendered_text, result.deployed_text, result.diff)
            for result in results] == [(True, "deployed", "deployed", None)] * 3


def test_extract_default_extracts_xml_values() -> None:
    results = [sc_compose.extract_variables(
        "<name>{{ name }}</name>", "<name>Ada</name>", **options
    ) for options in _variants("format", "xml")]
    assert [result.values for result in results] == [{"name": "Ada"}] * 3
    assert [[(occurrence.variable, occurrence.rendered_text)
             for occurrence in result.occurrences] for result in results] == [
        [("name", "Ada")]
    ] * 3


def test_collect_empty_inline_default_preserves_explicit_environment() -> None:
    results = [sc_compose.collect_variables(
        env={"DEFAULT_NAME": "Ada", "IGNORED": "other"}, env_prefix="DEFAULT_", **options
    ) for options in _variants("var", ())]
    assert results == [{"name": "Ada"}] * 3


def _initialize(kind: str, path: Path, **options):
    if kind == "frontmatter":
        return sc_compose.frontmatter_init(path, **options)
    return sc_compose.template_init(path, [(1, {"name": "Ada"})], **options)


@pytest.mark.parametrize("kind", ["frontmatter", "template"])
def test_initializer_dry_run_default_writes_the_planned_template(tmp_path: Path, kind: str) -> None:
    observed = []
    original = "hello {{ name }}\n" if kind == "frontmatter" else "hello Ada\n"
    for index, options in enumerate(_variants("dry_run", False)):
        path = tmp_path / f"{index}.j2"
        path.write_text(original, encoding="utf-8")
        result = _initialize(kind, path, **options)
        written = path.read_text(encoding="utf-8")
        assert written != original
        assert written.startswith(result.frontmatter_text)
        assert written.endswith("hello {{ name }}\n")
        observed.append((result.changed, result.would_change, result.frontmatter_text, written))
    assert observed[0] == observed[1] == observed[2]
    assert observed[0][:2] == (True, True)


@pytest.mark.parametrize("kind", ["frontmatter", "template"])
def test_initializer_force_default_preserves_existing_frontmatter(tmp_path: Path, kind: str) -> None:
    path = tmp_path / "existing.j2"
    original = "---\nrequired_variables: [name]\n---\nhello {{ name }}\n"
    path.write_text(original, encoding="utf-8")
    errors = []
    for options in _variants("force", False):
        error = expect_error(_initialize(kind, path, **options), "ERR_CONFIG_READONLY")
        assert type(error) is sc_compose.ScError
        assert error.class_name == "CONFIG"
        document = json.loads(error.to_json())
        assert document["code"] == error.code
        assert document["message"] == error.message
        assert document["hints"] == error.hints
        assert document["cause"] == error.cause
        errors.append((type(error), error.code, error.message, document))
        assert path.read_text(encoding="utf-8") == original
    assert errors[0] == errors[1] == errors[2]
    assert errors[0][1] == "ERR_CONFIG_READONLY"


@pytest.mark.parametrize("parameter", ["dry_run", "append"])
def test_write_defaults_write_text_without_appending(tmp_path: Path, parameter: str) -> None:
    (tmp_path / "template.j2").write_text("written text", encoding="utf-8")
    composed = sc_compose.compose(_request(tmp_path))
    observed = []
    for index, options in enumerate(_variants(parameter, False)):
        output = tmp_path / f"output-{index}.txt"
        result = sc_compose.write_composed(composed, output=output, **options)
        assert output.read_text(encoding="utf-8") == "written text"
        observed.append((result.bytes_written, result.would_change, result.appended))
    assert observed == [(len(b"written text"), None, False)] * 3


def test_workspace_default_creates_prompts_and_gitignore(tmp_path: Path) -> None:
    observed = []
    for index, options in enumerate(_variants("dry_run", False)):
        root = tmp_path / str(index)
        root.mkdir()
        result = sc_compose.init_workspace(root, **options)
        assert (root / ".prompts").is_dir()
        assert result.prompts_dir == canonical(root / ".prompts")
        observed.append(((root / ".gitignore").read_text(encoding="utf-8"),
                         result.gitignore_updated, result.validation_passed,
                         result.scanned_templates, [item.code for item in result.recommendations]))
    assert observed == [(".prompts/\n", True, True, [], [])] * 3


def test_lint_empty_templates_and_current_root_defaults_in_controlled_child(tmp_path: Path) -> None:
    root = tmp_path / "workspace"
    root.mkdir()
    (root / "invalid.json.j2").write_text('{"value": "{{ value }}"}', encoding="utf-8")
    home = tmp_path / "home"
    home.mkdir()
    environment = {key: value for key, value in os.environ.items()
                   if not key.startswith("SC_COMPOSE")}
    environment.update(HOME=str(home), USERPROFILE=str(home),
                       XDG_CONFIG_HOME=str(home / ".config"), APPDATA=str(home / "AppData"))
    environment["PYTHONPATH"] = str(Path(sc_compose.__file__).resolve().parent.parent)
    script = textwrap.dedent("""
        import json
        import sc_compose
        results = []
        for templates in ({}, {"templates": ()}, {"templates": None}):
            for root in ({}, {"root": "."}, {"root": None}):
                report = sc_compose.lint_templates(**templates, **root)
                results.append({"payload": report.payload, "diagnostics": report.diagnostics})
        print(json.dumps(results))
    """)
    child = run_with_failure_output(
        [sys.executable, "-c", script], purpose="lint default equivalence in isolated cwd",
        cwd=root, env=environment, capture_output=True, text=True,
    )
    assert child.returncode == 0, child.stdout + child.stderr
    results = json.loads(child.stdout)
    assert len(results) == 9
    assert all(result == results[0] for result in results)
    assert [finding["diagnostic_code"] for finding in results[0]["payload"]["findings"]] == [
        "ERR_JSON_MODE_CONTRACT"
    ]
