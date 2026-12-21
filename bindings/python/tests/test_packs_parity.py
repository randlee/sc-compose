from __future__ import annotations

import json
from pathlib import Path

import pytest
import sc_compose

from _cli import cli_payload as _cli_payload
from _cli import cli_run as _cli_run
from _errors import assert_document, expect_error


def test_pt018_examples_discovery_and_lookup(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, sc_compose_cli: Path
) -> None:
    data = tmp_path / "data"
    examples = data / "examples"
    examples.mkdir(parents=True)
    (examples / "hello.j2").write_text(
        "---\nrequired_variables: [name]\n---\nHello {{ name }}!\n", encoding="utf-8"
    )
    sample_vars = examples / "hello.sample-vars.json"
    sample_vars.write_text('{"name": "Casey"}\n', encoding="utf-8")
    monkeypatch.setenv("SC_COMPOSE_DATA_DIR", str(data))
    listed = sc_compose.list_examples(data_dir=data)
    cli = _cli_payload(sc_compose_cli, "examples", "list", "--json")
    assert [
        {
            "name": item.name,
            "path": item.path,
            "required_variables": item.required_variables,
            "sample_vars": item.sample_vars,
        }
        for item in listed
    ] == [
        {key: pack[key] for key in ("name", "path", "required_variables", "sample_vars")}
        for pack in cli["packs"]
    ]
    assert listed[0].required_variables == ["name"]
    assert listed[0].sample_vars == sample_vars.as_posix()
    assert [item.name for item in sc_compose.list_examples()] == ["hello"]
    pack = sc_compose.get_example("hello", data_dir=data)
    assert isinstance(pack, sc_compose.TemplatePack)
    assert pack.root == examples.as_posix()
    assert pack.template_path == "hello.j2"
    assert pack.input_defaults == {}
    rendered = tmp_path / "rendered.txt"
    output = _cli_run(
        sc_compose_cli, "examples", "hello", "--var", "name=Casey", "--output", str(rendered)
    )
    assert output.returncode == 0, output.stderr
    request = sc_compose.ComposeRequest.create(
        root=examples,
        mode=sc_compose.ComposeMode.file("hello.j2"),
        vars_input={"name": "Casey"},
    )
    assert sc_compose.compose_file(request).rendered_text.encode("utf-8") == rendered.read_bytes()
    assert sc_compose.get_example("missing", data_dir=data) is None
    monkeypatch.chdir(tmp_path)
    assert sc_compose.get_example("hello", data_dir=Path("data")).root == examples.as_posix()
    with pytest.raises(AttributeError):
        listed[0].name = "changed"


def test_pt019_templates_list_metadata(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, sc_compose_cli: Path
) -> None:
    templates = tmp_path / "templates"
    pack = templates / "hello"
    pack.mkdir(parents=True)
    (pack / "main.j2").write_text("Hello", encoding="utf-8")
    (pack / "template.json").write_text(json.dumps({"description": "café", "version": "1"}), encoding="utf-8")
    monkeypatch.setenv("SC_COMPOSE_TEMPLATE_DIR", str(templates))
    listed = sc_compose.list_templates(templates_dir=templates)
    assert [{"name": item.name, "path": item.path} for item in listed] == _cli_payload(
        sc_compose_cli, "templates", "list", "--json"
    )["packs"]
    assert listed[0].description == "café"
    assert listed[0].version == "1"
    assert sc_compose.list_templates()[0].path == pack.as_posix()
    assert sc_compose.list_templates(templates_dir=tmp_path / "missing") == []
    loaded = sc_compose.get_template("hello", templates_dir=templates)
    assert isinstance(loaded, sc_compose.TemplatePack)
    assert loaded.root == pack.as_posix()
    assert loaded.template_path == "main.j2"
    assert sc_compose.get_template("missing", templates_dir=templates) is None


def test_pt020_add_template_and_duplicate_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, sc_compose_cli: Path
) -> None:
    templates = tmp_path / "templates"
    source = tmp_path / "source.j2"
    source.write_text("Hello café\n", encoding="utf-8")
    monkeypatch.setenv("SC_COMPOSE_TEMPLATE_DIR", str(templates))
    cli = _cli_payload(sc_compose_cli, "templates", "add", str(source), "hello", "--json")
    destination = Path(cli["destination"])
    original = {item.name: item.read_bytes() for item in destination.iterdir()}
    for item in destination.iterdir():
        item.unlink()
    destination.rmdir()
    result = sc_compose.add_template(source, name="hello", templates_dir=templates)
    assert isinstance(result, sc_compose.TemplateAddResult)
    assert {key: getattr(result, key) for key in ("name", "source", "destination", "changed")} == cli
    assert {item.name: item.read_bytes() for item in destination.iterdir()} == original
    caught = expect_error(sc_compose.add_template(source, name="hello", templates_dir=templates), "ERR_CONFIG_TEMPLATE_EXISTS")
    assert caught.class_name == "CONFIG"
    failed = _cli_run(sc_compose_cli, "templates", "add", str(source), "hello", "--json")
    assert failed.returncode != 0
    diagnostic = json.loads(failed.stdout)["diagnostics"][0]
    assert caught.code == diagnostic["code"] == "ERR_CONFIG_TEMPLATE_EXISTS"
    assert caught.hints == diagnostic["hints"]
    assert len(diagnostic["hints"]) == 2
    assert diagnostic["hints"][0].startswith("inspect ")
    assert diagnostic["hints"][1] == "Delete the existing template or use a different name."
    assert sc_compose.add_template(source, name="default-root").destination == (templates / "default-root").as_posix()


def test_suggest_example_matches_and_reports_listing_failure(tmp_path: Path) -> None:
    data = tmp_path / "data"
    examples = data / "examples"
    examples.mkdir(parents=True)
    (examples / "hello.j2").write_text("hello", encoding="utf-8")
    assert sc_compose.suggest_example("helo", data_dir=data) == "hello"
    assert sc_compose.suggest_example("completely-different", data_dir=data) is None
    (examples / "hello.html.j2").write_text("collision", encoding="utf-8")
    listed = sc_compose.list_examples(data_dir=data)
    suggested = sc_compose.suggest_example("helo", data_dir=data)
    assert isinstance(listed, sc_compose.ScError)
    assert isinstance(suggested, sc_compose.ScError)
    assert listed.class_name == suggested.class_name == "CONFIG"
    assert suggested.code == listed.code


def test_suggest_example_reports_same_read_error_as_listing(tmp_path: Path) -> None:
    data = tmp_path / "data"
    data.mkdir()
    (data / "examples").write_text("not a directory", encoding="utf-8")
    listed = expect_error(sc_compose.list_examples(data_dir=data), "ERR_IO")
    suggested = expect_error(sc_compose.suggest_example("helo", data_dir=data), "ERR_IO")
    assert listed.code == suggested.code == "ERR_IO"


def test_pack_manifest_error_keeps_cause_in_the_chain_once(tmp_path: Path) -> None:
    templates = tmp_path / "templates"
    pack = templates / "broken"
    pack.mkdir(parents=True)
    manifest = pack / "template.json"
    manifest.write_text("{", encoding="utf-8")

    caught = expect_error(sc_compose.get_template("broken", templates_dir=templates), "ERR_CONFIG_PARSE")
    assert caught.class_name == "CONFIG"

    assert caught.code == "ERR_CONFIG_PARSE"
    cause = "EOF while parsing an object at line 1 column 1"
    assert caught.message == f"failed to parse {manifest}"
    assert cause in caught.cause[0]["message"]
    assert cause not in caught.message


def test_get_template_recovery_hint_uses_library_display(tmp_path: Path) -> None:
    templates = tmp_path / "templates"
    (templates / "broken").mkdir(parents=True)

    caught = expect_error(sc_compose.get_template("broken", templates_dir=templates), "ERR_CONFIG_PACK_NOT_RENDERABLE")
    assert caught.class_name == "CONFIG"

    assert caught.code == "ERR_CONFIG_PACK_NOT_RENDERABLE"
    hints = [
        "Keep exactly one root .j2 file in the pack and give each example pack a unique name.",
    ]
    assert caught.hints == hints
    assert_document(caught, {
        "schema": "sc-error/1", "code": "ERR_CONFIG_PACK_NOT_RENDERABLE",
        "class": "CONFIG", "severity": "error",
        "message": f"template pack {templates / 'broken'} is not renderable because it has 0 root-level `*.j2` files",
        "details": {"hint_kinds": [{"kind": "review_configuration", "key": "add a root .j2 file"}]},
        "hints": hints, "cause": [],
    })


def _cli_hints(sc_compose_cli: Path, *args: str) -> list:
    failed = _cli_run(sc_compose_cli, *args, "--json")
    assert failed.returncode != 0
    return json.loads(failed.stdout)["diagnostics"][0]["hints"]


def test_not_renderable_pack_hint_is_the_same_in_cli_and_wheel(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, sc_compose_cli: Path
) -> None:
    templates = tmp_path / "templates"
    (templates / "broken").mkdir(parents=True)
    monkeypatch.setenv("SC_COMPOSE_TEMPLATE_DIR", str(templates))
    caught = expect_error(sc_compose.get_template("broken", templates_dir=templates), "ERR_CONFIG_PACK_NOT_RENDERABLE")
    cli = _cli_hints(sc_compose_cli, "templates", "broken")
    assert caught.hints == cli
    assert len(cli) == 1


def test_append_without_final_newline_hints_are_the_same_in_cli_and_wheel(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    template = tmp_path / "r.json.j2"
    template.write_text('{"name": {{ name }}}', encoding="utf-8")
    records = tmp_path / "records.jsonl"
    records.write_text('{"old": 1}', encoding="utf-8")
    result = sc_compose.compose(
        sc_compose.ComposeRequest.create(
            root=tmp_path, mode=sc_compose.ComposeMode.file(template.name), vars_input={"name": "Ada"}
        )
    )
    caught = expect_error(sc_compose.write_composed(result, output=records, append=True), "ERR_RENDER_APPEND_NO_FINAL_NEWLINE")
    cli = _cli_hints(
        sc_compose_cli, "render", "--file", str(template), "--var", "name=Ada",
        "--append", str(records), "--root", str(tmp_path),
    )
    assert cli == [f"inspect {records}", "Add a final newline to the append target."]
    assert caught.hints == cli


def test_init_of_a_missing_root_hint_is_the_same_in_cli_and_wheel(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    missing = tmp_path / "missingroot"
    caught = expect_error(sc_compose.init_workspace(missing), "ERR_IO")
    cli = _cli_hints(sc_compose_cli, "init", "--root", str(missing))
    assert cli == [
        f"inspect {missing}",
        "Check that the path in details exists, is the right kind of file and is readable or writable by this user, then retry.",
    ]
    assert caught.hints == cli


# `ERR_CONFIG_PACK_NOT_FOUND` is raised by the CLI when a pack lookup returns nothing. The wheel's
# `get_example` and `get_template` return `None` for a missing pack, so the wheel has no cell for it;
# `a_missing_pack_emits_the_catalog_hint_once_in_json` in the CLI tests covers the code.


def test_init_of_a_regular_file_names_the_root_in_cli_and_wheel(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    not_a_directory = tmp_path / "afile"
    not_a_directory.write_text("x", encoding="utf-8")
    caught = expect_error(sc_compose.init_workspace(not_a_directory), "ERR_IO")
    failed = _cli_run(sc_compose_cli, "init", "--root", str(not_a_directory), "--json")
    assert failed.returncode != 0
    diagnostic = json.loads(failed.stdout)["diagnostics"][0]
    assert caught.code == diagnostic["code"] == "ERR_IO"
    assert str(not_a_directory) in caught.message
    assert str(not_a_directory) in diagnostic["message"]
    assert ".gitignore" not in caught.message
    assert ".gitignore" not in diagnostic["message"]


def test_render_template_bytes_equal_the_cli_render_of_a_newline_terminated_template(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    source = "Hello {{ name }}\n"
    template = tmp_path / "t.md"
    template.write_text(source, encoding="utf-8", newline="")
    output = tmp_path / "out.md"
    common = ["render", "--root", str(tmp_path), "--file", str(template), "--var", "name=Ada"]
    wheel = sc_compose.render_template(source, {"name": "Ada"})
    assert _cli_run(sc_compose_cli, *common, "--output", str(output)).returncode == 0
    # The renderer drops one final newline; the wheel and the CLI file output agree byte for byte.
    assert wheel.encode("utf-8") == output.read_bytes() == b"Hello Ada"
    assert _cli_payload(sc_compose_cli, *common, "--json")["body"] == wheel
    # Plain CLI stdout is the same text plus the newline `render` prints after it.
    assert _cli_run(sc_compose_cli, *common).stdout == wheel + "\n"
