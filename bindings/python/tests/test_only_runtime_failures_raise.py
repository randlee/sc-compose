"""Valid runtime getters return values; fallible calls return error values."""
import pytest
import sc_compose as sc

from test_scerror_union import CASES


def test_valid_objects_return_normally(tmp_path, isolated_home):
    template = tmp_path / "valid.j2"
    template.write_text("hello", encoding="utf-8")
    lint = sc.lint_templates([template], root=tmp_path)
    assert type(lint) is sc.LintReport
    assert isinstance(lint.payload, dict)
    assert lint.diagnostics == []
    parsed = sc.parse_template_document("---\ndefaults: {name: Ada}\nmetadata: {owner: tests}\n---\nhello {{ name }}\n")
    assert type(parsed) is sc.ParsedTemplate
    assert parsed.frontmatter.defaults == {"name": "Ada"}
    assert parsed.frontmatter.metadata == {"owner": "tests"}
    assert parsed.frontmatter.diagnostics == []
    config = sc.PassConfig.create(1, defaults={"name": "Ada"}, metadata={"owner": "tests"})
    assert type(config) is sc.PassConfig
    assert config.defaults == {"name": "Ada"}
    assert config.metadata == {"owner": "tests"}
    extracted = sc.extract_variables('{"name": "{{ name }}"}', '{"name": "Ada"}', format="json")
    assert type(extracted) is sc.ExtractionReport
    assert extracted.values == {"name": "Ada"}
    assert extracted.diagnostics == []


@pytest.mark.parametrize("name,args,kwargs,row_id", CASES, ids=[row[0] for row in CASES])
def test_scerror_never_raised_by_fallible_calls(name, args, kwargs, row_id):
    error = getattr(sc, name)(*args, **kwargs)
    assert type(error) is sc.ScError
    assert error.code == "ERR_ARGUMENT"
    assert not isinstance(error, BaseException)
