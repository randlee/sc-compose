from __future__ import annotations

import json
from pathlib import Path
import subprocess

import pytest
import sc_compose
from _errors import expect_error
from _cli import cli_payload as _cli_payload
from _cli import cli_run as _cli_run


def test_cli_run_invokes_prebuilt_executable_without_cargo(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    executable = tmp_path / "sc-compose"
    calls = []

    def completed(command, **options):
        calls.append((command, options))
        return subprocess.CompletedProcess(command, 0, "ok", "")

    monkeypatch.setattr(subprocess, "run", completed)
    assert _cli_run(executable, "--version").stdout == "ok"
    assert len(calls) == 1
    command, options = calls[0]
    assert command == [str(executable), "--version"]
    assert options["cwd"] == Path(__file__).resolve().parents[3]
    assert options["check"] is False
    assert options["capture_output"] is True
    assert options["text"] is True
    assert options["timeout"] > 0


def test_cli_run_timeout_reports_output_without_retry(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    executable = tmp_path / "sc-compose"
    calls = []

    def stalled(command, **options):
        calls.append(command)
        raise subprocess.TimeoutExpired(
            command,
            options.get("timeout", 1),
            output="child stdout",
            stderr="child stderr",
        )

    monkeypatch.setattr(subprocess, "run", stalled)
    with pytest.raises(pytest.fail.Exception) as failure:
        _cli_run(executable, "--version")

    assert "child stdout" in str(failure.value)
    assert "child stderr" in str(failure.value)
    assert calls == [[str(executable), "--version"]]


def test_collect_variables_uses_library_precedence_with_controlled_environment(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    variables = sc_compose.collect_variables(
        var=["name=inline"],
        env_prefix="SC_",
        env={
            "SC_NAME": "environment",
            "SC_GREETING": "Hello",
            "SC_OTHER": "value",
            "IGNORED": "value",
        },
    )

    assert variables == {"greeting": "Hello", "name": "inline", "other": "value"}

    root = tmp_path.resolve()
    template = root / "parity.md.j2"
    template.write_text("{{ greeting }} {{ name }}", encoding="utf-8")
    try:
        request = sc_compose.ComposeRequest.create(
            root=root,
            mode=sc_compose.ComposeMode.file(template.name),
            vars_input=variables,
        )
        wheel_result = sc_compose.compose(request)
        cli = _cli_payload(
            sc_compose_cli,
            "render",
            "--mode",
            "file",
            "--root",
            str(root),
            "--file",
            template.name,
            "--env-prefix",
            "PT_",
            "--var",
            "name=inline",
            "--json",
            env={"PT_NAME": "environment", "PT_GREETING": "Hello"},
        )
        assert wheel_result.rendered_text == cli["body"]
    finally:
        template.unlink(missing_ok=True)


def test_load_var_file_preserves_json_value_types(tmp_path: Path, sc_compose_cli: Path) -> None:
    path = tmp_path / "vars.json"
    path.write_text('{"enabled": true, "count": 3, "label": "three"}', encoding="utf-8")

    assert sc_compose.load_var_file(path) == {
        "enabled": True,
        "count": 3,
        "label": "three",
    }

    template = tmp_path / "values.json.j2"
    template.write_text(
        '{"enabled": {{ enabled }}, "count": {{ count }}, "label": {{ label }}}',
        encoding="utf-8",
    )
    variables = sc_compose.load_var_file(path)
    request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=sc_compose.ComposeMode.file(template.name),
        vars_input=variables,
    )
    wheel_result = sc_compose.compose(request)
    cli = _cli_payload(
        sc_compose_cli,
        "render",
        "--mode",
        "file",
        "--root",
        str(tmp_path),
        "--file",
        template.name,
        "--var-file",
        str(path),
        "--json",
    )
    assert wheel_result.rendered_text == cli["body"]


def test_compose_request_guidance_and_prompt_match_cli(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    template = tmp_path / "guidance.md.j2"
    template.write_text("hello {{ name }}", encoding="utf-8")
    request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=sc_compose.ComposeMode.file(template.name),
        vars_input={"name": "Ada"},
        guidance_block="guidance",
        user_prompt="prompt",
    )

    wheel_result = sc_compose.compose(request)
    cli = _cli_payload(
        sc_compose_cli,
        "render",
        "--mode",
        "file",
        "--root",
        str(tmp_path),
        "--file",
        template.name,
        "--var",
        "name=Ada",
        "--guidance",
        "guidance",
        "--prompt",
        "prompt",
        "--json",
    )

    assert wheel_result.rendered_text == cli["body"]


def test_malformed_json_template_is_rejected_by_wheel_and_cli(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    template = tmp_path / "malformed.json.j2"
    template.write_text('{"value": {{ value }},}', encoding="utf-8")
    request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=sc_compose.ComposeMode.file(template.name),
        vars_input={"value": 1},
    )

    wheel_error = expect_error(sc_compose.compose(request), "ERR_RENDER_JSON_MALFORMED")
    assert type(wheel_error) is sc_compose.ScError
    assert wheel_error.class_name == "VALIDATION"
    assert json.loads(wheel_error.to_json())["code"] == wheel_error.code

    output = _cli_run(
        sc_compose_cli,
        "render",
        "--mode",
        "file",
        "--root",
        str(tmp_path),
        "--file",
        template.name,
        "--var",
        "value=1",
        "--output",
        str(tmp_path / "output.json"),
        "--json",
    )
    assert output.returncode == 2
    cli_envelope = json.loads(output.stdout)
    assert cli_envelope["diagnostics"][0]["code"] == wheel_error.code
    assert wheel_error.code == "ERR_RENDER_JSON_MALFORMED"
    assert not (tmp_path / "output.json").exists()


def test_template_init_wraps_frontmatter_init_result_without_writing_during_dry_run(
    tmp_path: Path,
) -> None:
    path = tmp_path / "template.md.j2"
    original = "# Greeting\nHello Ada\n"
    path.write_text(original, encoding="utf-8")

    result = sc_compose.template_init(
        path,
        [(1, {"name": "Ada"})],
        dry_run=True,
    )

    assert isinstance(result, sc_compose.FrontmatterInitResult)
    assert result.target_path == str(path.resolve())
    assert "name" in {str(variable) for variable in result.discovered_variables}
    assert result.changed is False
    assert result.would_change is True
    assert path.read_text(encoding="utf-8") == original


def test_template_init_matches_cli_result_and_written_template(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    original = "# Greeting\nHello Ada\n"
    cli_path = tmp_path / "cli.md.j2"
    wheel_path = tmp_path / "wheel.md.j2"
    cli_path.write_text(original, encoding="utf-8")
    wheel_path.write_text(original, encoding="utf-8")

    cli = _cli_payload(
        sc_compose_cli,
        "template-init",
        str(cli_path),
        "--json",
        "--pass",
        "1",
        "--var",
        "name=Ada",
    )
    wheel = sc_compose.template_init(wheel_path, [(1, {"name": "Ada"})])

    assert cli["template_added"] is wheel.changed
    assert cli["would_change"] is wheel.would_change
    assert cli["vars"] == [str(value) for value in wheel.discovered_variables]
    assert cli_path.read_text(encoding="utf-8") == wheel_path.read_text(encoding="utf-8")


def test_write_composed_wraps_file_dry_run_and_append_operations(tmp_path: Path) -> None:
    template = tmp_path / "result.json.j2"
    template.write_text('{"name": {{ name }}}', encoding="utf-8")
    request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=sc_compose.ComposeMode.file(template.name),
        vars_input={"name": "Ada"},
    )
    result = sc_compose.compose(request)

    output = tmp_path / "out.json"
    written = sc_compose.write_composed(result, output=output)
    assert isinstance(written, sc_compose.WriteResult)
    assert output.read_text(encoding="utf-8") == result.rendered_text
    assert written.bytes_written == len(result.rendered_text.encode("utf-8"))
    assert written.appended is False

    preview = sc_compose.write_composed(result, output=output, dry_run=True)
    assert preview.would_change is False
    assert preview.bytes_written is None

    records = tmp_path / "records.jsonl"
    records.write_text("", encoding="utf-8")
    appended = sc_compose.write_composed(result, output=records, append=True)
    assert appended.appended is True
    assert json.loads(records.read_text(encoding="utf-8")) == {"name": "Ada"}


def test_write_composed_preserves_io_error_message_and_cause(tmp_path: Path) -> None:
    template = tmp_path / "result.md.j2"
    template.write_text("hello", encoding="utf-8")
    result = sc_compose.compose(
        sc_compose.ComposeRequest.create(
            root=tmp_path,
            mode=sc_compose.ComposeMode.file(template.name),
        )
    )
    output_directory = tmp_path / "output-directory"
    output_directory.mkdir()

    error = expect_error(sc_compose.write_composed(result, output=output_directory), "ERR_RENDER_WRITE")
    assert type(error) is sc_compose.ScError
    assert error.code == "ERR_RENDER_WRITE"
    assert error.class_name == "RENDER"
    assert "failed to write" in str(error)
    assert error.cause
    assert error.cause[0]["message"]
    assert error.cause[0]["message"] not in error.message
    document = json.loads(error.to_json())
    assert document["code"] == error.code
    assert document["details"] == error.details
    assert document["hints"] == error.hints
    assert document["cause"] == error.cause


def test_python_validate_check_render_matches_cli_report(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    template = tmp_path / "validate.md.j2"
    template.write_text(
        "---\nrequired_variables:\n  - name\n---\n{{ name }}\n",
        encoding="utf-8",
    )
    request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=sc_compose.ComposeMode.file(template.name),
        policy=sc_compose.ComposePolicy.create(strict_undeclared_variables=True),
    )

    wheel_report = sc_compose.validate(request, check_render=True)
    cli_output = _cli_run(
        sc_compose_cli,
        "validate",
        "--mode",
        "file",
        "--root",
        str(tmp_path),
        "--file",
        template.name,
        "--strict",
        "--check-render",
        "--json",
    )
    assert cli_output.returncode == 2
    cli_report = json.loads(cli_output.stdout)["payload"]

    assert wheel_report.ok is cli_report["valid"] is False
    assert wheel_report.check_state == cli_report["state"] == "context_required"
    wheel_codes = [diagnostic.code for diagnostic in [*wheel_report.warnings, *wheel_report.errors]]
    cli_codes = [diagnostic["code"] for diagnostic in cli_report["diagnostics"]]
    assert wheel_codes == cli_codes
    assert wheel_codes


def test_write_composed_file_dry_run_and_append_match_cli(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    template = tmp_path / "result.json.j2"
    template.write_text('{"name": {{ name }}}', encoding="utf-8")
    request = sc_compose.ComposeRequest.create(
        root=tmp_path,
        mode=sc_compose.ComposeMode.file(template.name),
        vars_input={"name": "Ada"},
    )
    result = sc_compose.compose(request)

    cli_file = tmp_path / "cli.json"
    wheel_file = tmp_path / "wheel.json"
    cli_file_result = _cli_payload(
        sc_compose_cli,
        "render",
        "--mode",
        "file",
        "--root",
        str(tmp_path),
        "--file",
        template.name,
        "--var",
        "name=Ada",
        "--output",
        str(cli_file),
        "--json",
    )
    wheel_file_result = sc_compose.write_composed(result, output=wheel_file)
    assert cli_file_result["bytes_written"] == wheel_file_result.bytes_written
    assert cli_file.read_bytes() == wheel_file.read_bytes() == result.rendered_text.encode()

    cli_file.write_text("old", encoding="utf-8")
    wheel_file.write_text("old", encoding="utf-8")
    cli_dry_run = _cli_payload(
        sc_compose_cli,
        "render",
        "--mode",
        "file",
        "--root",
        str(tmp_path),
        "--file",
        template.name,
        "--var",
        "name=Ada",
        "--output",
        str(cli_file),
        "--dry-run",
        "--json",
    )
    wheel_dry_run = sc_compose.write_composed(result, output=wheel_file, dry_run=True)
    assert cli_dry_run["would_change"] is wheel_dry_run.would_change
    assert cli_file.read_text(encoding="utf-8") == wheel_file.read_text(encoding="utf-8") == "old"

    cli_records = tmp_path / "cli.jsonl"
    wheel_records = tmp_path / "wheel.jsonl"
    initial = '{"existing":true}\n'
    cli_records.write_text(initial, encoding="utf-8")
    wheel_records.write_text(initial, encoding="utf-8")
    cli_append = _cli_payload(
        sc_compose_cli,
        "render",
        "--mode",
        "file",
        "--root",
        str(tmp_path),
        "--file",
        template.name,
        "--var",
        "name=Ada",
        "--append",
        str(cli_records),
        "--json",
    )
    wheel_append = sc_compose.write_composed(result, output=wheel_records, append=True)
    assert cli_append["bytes_written"] == wheel_append.bytes_written
    assert cli_append["appended"] is wheel_append.appended
    assert cli_records.read_bytes() == wheel_records.read_bytes()
