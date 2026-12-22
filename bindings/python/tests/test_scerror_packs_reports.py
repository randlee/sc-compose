"""Pack and report entry points preserve the canonical returned error contract."""
import json
import re
from pathlib import Path

import pytest
import sc_compose as sc

from _errors import expect_error


BAD = object()
CASES = [
    ("list_examples", (), {"data_dir": BAD}, "list_examples.data_dir"),
    ("suggest_example", (BAD,), {}, "suggest_example.name"),
    ("get_example", (BAD,), {}, "get_example.name"),
    ("list_templates", (), {"templates_dir": BAD}, "list_templates.templates_dir"),
    ("get_template", (BAD,), {}, "get_template.name"),
    ("add_template", (BAD,), {}, "add_template.source"),
    ("reports_init", (BAD,), {}, "reports_init.root"),
    ("reports_smoke", (BAD,), {"fixture": "fixture", "vars": "vars"}, "reports_smoke.root"),
    ("reports_index", (BAD,), {}, "reports_index.root"),
    ("reports_verify", (BAD,), {}, "reports_verify.root"),
    ("report_catalog", (BAD,), {}, "report_catalog.root"),
    ("report_render_many", (BAD,), {"id": "report", "glob": "*.txt", "output_dir": "out"}, "report_render_many.root"),
    ("reports_finalize", (BAD,), {"report_id": "report", "kind": "test", "entrypoint": "index.html"}, "reports_finalize.root"),
    ("reports_render_spec", (BAD,), {"spec_path": "spec.json"}, "reports_render_spec.root"),
    ("reports_publish_manifest", (BAD,), {}, "reports_publish_manifest.root"),
]
SOURCE = Path(__file__).resolve().parents[1] / "src"
PARAMS = {row["id"]: row for row in json.loads((SOURCE / "convert/params.json").read_text())}


def test_cases_cover_every_registered_function():
    registered = set()
    for module in ("packs.rs", "reports.rs"):
        registered.update(re.findall(r"wrap_pyfunction!\((\w+), module\)", (SOURCE / module).read_text()))
    assert len(CASES) == len(registered) == 15
    assert {name for name, *_ in CASES} == registered


@pytest.mark.parametrize("name,args,kwargs,row_id", CASES, ids=[row[0] for row in CASES])
def test_wrong_types_return_complete_error(name, args, kwargs, row_id):
    result = expect_error(getattr(sc, name)(*args, **kwargs), "ERR_ARGUMENT")
    assert type(result) is sc.ScError
    document = json.loads(result.to_json())
    assert document["schema"] == "sc-error/1"
    assert document["code"] == result.code
    assert document["class"] == result.class_name == "ARGUMENT"
    assert document["severity"] == result.severity == "error"
    assert document["message"] == result.message == str(result)
    assert document["details"] == result.details
    assert document["hints"] == result.hints
    assert document["cause"] == result.cause
    row = PARAMS[row_id]
    assert result.details["argument"] == {"name": row["name"], "expected": row["expected"], "given": "object"}
    assert result.hints
    assert not isinstance(result, BaseException)


def test_packs_values_and_library_errors(tmp_path):
    templates = tmp_path / "templates"
    assert sc.list_templates(templates_dir=templates) == []
    assert sc.get_template("missing", templates_dir=templates) is None
    source = tmp_path / "source.j2"
    source.write_text("Hello {{ name }}", encoding="utf-8")
    added = sc.add_template(source, name="sample", templates_dir=templates)
    assert type(added) is sc.TemplateAddResult
    assert added.changed
    assert (templates / "sample" / "source.j2").read_text(encoding="utf-8") == "Hello {{ name }}"
    expect_error(sc.add_template(source, name="sample", templates_dir=templates), "ERR_CONFIG_TEMPLATE_EXISTS")


def test_reports_values_and_library_errors(tmp_path):
    initialized = sc.reports_init(tmp_path)
    assert type(initialized) is sc.ReportsInitResult
    assert initialized.created_paths
    expect_error(sc.reports_verify(tmp_path), "ERR_ARGUMENT")
    conflict = expect_error(sc.report_render_many(
        tmp_path, id="report", glob="*.txt", output_dir="out", template="one", family="two"
    ), "ERR_ARGUMENT")
    row = PARAMS["report_render_many.template_without_family"]
    assert conflict.details["argument"] == {"name": row["name"], "expected": row["expected"], "given": "str"}
    assert not (tmp_path / "out").exists()
