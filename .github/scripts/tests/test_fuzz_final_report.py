"""The fuzz campaign's final report cannot be rendered without its PR, commit and report path."""

from pathlib import Path

import pytest
import sc_compose

ROOT = Path(__file__).resolve().parents[3]
TEMPLATE = ".claude/skills/adversarial-fuzzing/templates/fuzz-final-report.md.j2"
COUNTS = ("workers", "failed_workers", "iterations", "confirmed_bugs", "intentional_boundaries", "inconclusive",
          "promoted_tests")


def values():
    return {
        "pr": 1234,
        "commit": "0123456789abcdef0123456789abcdef01234567",
        "report_path": "site/reports/20260101-1-fuzz-report.html",
        "summary": {name: number for number, name in enumerate(COUNTS, 10)},
        "findings": [{"id": "FUZZ-001", "status": "confirmed_bug", "summary": "wrong output"}],
    }


def render(variables):
    return sc_compose.compose_file(sc_compose.ComposeRequest.create(
        root=ROOT,
        mode=sc_compose.ComposeMode.file(TEMPLATE),
        vars_input=variables,
        policy=sc_compose.ComposePolicy.create(strict_undeclared_variables=True),
    ))


def test_final_report_names_the_pr_commit_report_and_results():
    text = render(values()).rendered_text
    for line in ("- PR: #1234", "- Commit: 0123456789abcdef0123456789abcdef01234567",
                 "- Report: site/reports/20260101-1-fuzz-report.html", "| 10 | 11 | 12 | 13 | 14 | 15 | 16 |",
                 "- FUZZ-001 (confirmed_bug): wrong output"):
        assert line in text.splitlines()


def test_final_report_says_when_there_are_no_findings():
    assert "None." in render({**values(), "findings": []}).rendered_text.splitlines()


@pytest.mark.parametrize("missing", ["pr", "commit", "report_path", "summary", "findings"])
def test_final_report_is_refused_when_a_value_is_missing(missing):
    variables = values()
    del variables[missing]
    result = render(variables)
    assert isinstance(result, sc_compose.ScError)
    assert result.code == "ERR_VAL_MISSING_REQUIRED"


@pytest.mark.parametrize("missing", COUNTS)
def test_final_report_is_refused_when_a_count_is_missing(missing):
    variables = values()
    del variables["summary"][missing]
    result = render(variables)
    assert isinstance(result, sc_compose.ScError)
    assert result.code == "ERR_VAL_MISSING_NESTED_FIELD"
