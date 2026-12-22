"""scripts/check_fuzz_reports.py finds fuzz reports that no base branch has. Local git repositories only."""

import importlib.util
import io
import json
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
SPEC = importlib.util.spec_from_file_location("check_fuzz_reports", ROOT / "scripts/check_fuzz_reports.py")
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)
STEM = "20260101-1-fuzz-report"


def git(root, *args):
    subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", *args], cwd=root, check=True,
                   capture_output=True)


def write_report(root, stem=STEM):
    path = root / "site/reports" / f"{stem}.html"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("report", encoding="utf-8")


@pytest.fixture
def repo(tmp_path):
    git(tmp_path, "init", "--bare", "origin.git")
    git(tmp_path, "init", "repo")
    root = tmp_path / "repo"
    git(root, "commit", "--allow-empty", "-m", "start")
    git(root, "branch", "-M", "develop")
    git(root, "remote", "add", "origin", str(tmp_path / "origin.git"))
    git(root, "push", "origin", "develop")
    return root


def test_reports_nothing_when_no_report_is_waiting(repo, capsys):
    assert CHECK.main(repo) == 0
    assert capsys.readouterr().err == ""


def test_names_the_worktree_that_holds_an_uncommitted_report(repo, tmp_path, capsys):
    git(repo, "worktree", "add", "-b", "fuzz/one", str(tmp_path / "campaign"))
    write_report(tmp_path / "campaign")
    assert CHECK.main(repo) == 1
    message = capsys.readouterr().err
    assert STEM in message
    assert "campaign" in message


@pytest.mark.parametrize("base", ["develop", "integrate/phase-x"])
def test_names_the_pushed_branch_until_its_report_is_merged(repo, capsys, base):
    git(repo, "checkout", "-B", base)
    git(repo, "checkout", "-b", "fuzz/one")
    write_report(repo)
    git(repo, "add", ".")
    git(repo, "commit", "-m", "report")
    git(repo, "push", "origin", "fuzz/one")
    git(repo, "checkout", base)
    assert CHECK.main(repo) == 1
    assert f"{STEM} in refs/remotes/origin/fuzz/one" in capsys.readouterr().err

    git(repo, "merge", "--ff-only", "fuzz/one")
    git(repo, "push", "origin", base)
    assert CHECK.main(repo) == 0


def stop(repo, monkeypatch, message):
    monkeypatch.setattr("sys.stdin", io.StringIO(json.dumps({"last_assistant_message": message})))
    return CHECK.stop_hook(repo)


def result(**data):
    return "```json\n" + json.dumps({"success": True, "data": data, "error": None}) + "\n```"


def test_stop_hook_refuses_success_until_the_report_is_pushed(repo, monkeypatch, capsys):
    assert stop(repo, monkeypatch, result(summary={})) == 2
    assert "cannot be skipped" in capsys.readouterr().err

    finished = result(report_stem=STEM, report_pr=7)
    git(repo, "checkout", "-b", "fuzz/one")
    write_report(repo)
    assert stop(repo, monkeypatch, finished) == 2
    assert "not on a branch pushed to origin" in capsys.readouterr().err

    git(repo, "add", ".")
    git(repo, "commit", "-m", "report")
    git(repo, "push", "origin", "fuzz/one")
    assert stop(repo, monkeypatch, finished) == 0


@pytest.mark.parametrize("message", ["Waiting for four workers.", '{"success": false, "data": null, "error": {}}'])
def test_stop_hook_allows_interim_and_failed_results(repo, monkeypatch, message):
    assert stop(repo, monkeypatch, message) == 0
