import json
import subprocess
from pathlib import Path

import sc_composer_beads as beads

from test_contract import _resolve_sc_compose_cli


def test_missing_template_error_document_matches_cli(tmp_path: Path) -> None:
    root = tmp_path.resolve()
    missing = root / "missing.formula.toml.j2"
    output = root / "output.formula.toml"
    request = beads.BeadComposeRequest.create(root, missing, output, {})
    assert type(request) is beads.BeadComposeRequest
    result = beads.render(request)
    assert type(result) is beads.ScError
    assert result.code == "BEADS_TEMPLATE_PATH_INVALID"
    request_file = root / "request.json"
    request_file.write_text(json.dumps({
        "schema": request.schema,
        "operation": request.operation,
        "working_directory": request.working_directory,
        "template": request.template,
        "rendered_formula": request.rendered_formula,
        "compose_variables": request.compose_variables,
        "bead_variables": request.bead_variables,
    }), encoding="utf-8")
    completed = subprocess.run(
        [str(_resolve_sc_compose_cli()), "bead", "render", "--request", str(request_file), "--json"],
        cwd=root, capture_output=True, text=True, check=False, timeout=120,
    )
    assert completed.returncode != 0
    cli_error = json.loads(completed.stdout)["payload"]["error"]
    assert json.loads(result.to_json()) == cli_error


def test_missing_workspace_error_document_matches_cli(tmp_path: Path) -> None:
    root = tmp_path.resolve()
    missing = root / "missing.formula.toml.j2"
    output = root / "output.formula.toml"
    workspace = root / "missing-workspace"
    request = beads.BeadComposeRequest.create(workspace, missing, output, {})
    assert type(request) is beads.BeadComposeRequest
    result = beads.render(request)
    assert type(result) is beads.ScError
    assert result.code == "BEADS_TEMPLATE_PATH_INVALID"
    request_file = root / "request.json"
    request_file.write_text(json.dumps({
        "schema": request.schema,
        "operation": request.operation,
        "working_directory": request.working_directory,
        "template": request.template,
        "rendered_formula": request.rendered_formula,
        "compose_variables": request.compose_variables,
        "bead_variables": request.bead_variables,
    }), encoding="utf-8")
    completed = subprocess.run(
        [str(_resolve_sc_compose_cli()), "bead", "render", "--request", str(request_file), "--json"],
        cwd=root, capture_output=True, text=True, check=False, timeout=120,
    )
    assert completed.returncode != 0
    cli_error = json.loads(completed.stdout)["payload"]["error"]
    wheel_error = json.loads(result.to_json())
    assert wheel_error["details"]["stage"] == "request"
    assert wheel_error["cause"][0]["code"] == "ERR_IO"
    assert wheel_error["cause"][0]["details"]["path"] == str(workspace)
    assert wheel_error == cli_error


def test_file_workspace_error_document_matches_cli(tmp_path: Path) -> None:
    root = tmp_path.resolve()
    template = root / "existing.formula.toml.j2"
    template.write_text('[formula]\nname = "workspace-test"\nversion = 1\n', encoding="utf-8")
    output = root / "output.formula.toml"
    workspace = root / "file-workspace"
    workspace.write_text("a regular file is not a workspace directory", encoding="utf-8")
    request = beads.BeadComposeRequest.create(workspace, template, output, {})
    assert type(request) is beads.BeadComposeRequest
    result = beads.render(request)
    assert type(result) is beads.ScError
    assert result.code == "BEADS_TEMPLATE_PATH_INVALID"
    request_file = root / "request.json"
    request_file.write_text(json.dumps({
        "schema": request.schema,
        "operation": request.operation,
        "working_directory": request.working_directory,
        "template": request.template,
        "rendered_formula": request.rendered_formula,
        "compose_variables": request.compose_variables,
        "bead_variables": request.bead_variables,
    }), encoding="utf-8")
    completed = subprocess.run(
        [str(_resolve_sc_compose_cli()), "bead", "render", "--request", str(request_file), "--json"],
        cwd=root, capture_output=True, text=True, check=False, timeout=120,
    )
    assert completed.returncode != 0
    cli_error = json.loads(completed.stdout)["payload"]["error"]
    wheel_error = json.loads(result.to_json())
    assert wheel_error["details"]["stage"] == "request"
    assert wheel_error["cause"][0]["code"] == "ERR_IO"
    assert wheel_error["cause"][0]["cause"][0]["kind"] == "NotADirectory"
    assert wheel_error["cause"][0]["details"]["path"] == str(workspace)
    assert wheel_error == cli_error
