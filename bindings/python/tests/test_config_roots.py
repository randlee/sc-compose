"""Configuration is read at the wheel boundary using isolated process inputs."""

from pathlib import Path

import pytest
import sc_compose


@pytest.mark.parametrize("value", ["/", b"/"])
def test_allowed_roots_rejects_scalar_strings_and_bytes(value):
    with pytest.raises(sc_compose.ScConfigError, match="allowed_roots") as error:
        sc_compose.ComposePolicy(allowed_roots=value)
    assert error.value.code == "ERR_CONFIG_PARSE"


def test_allowed_roots_accepts_path_iterables(tmp_path):
    for roots in ([tmp_path], (tmp_path,), iter([tmp_path])):
        assert len(sc_compose.ComposePolicy(allowed_roots=roots).allowed_roots) == 1


@pytest.fixture
def layout(tmp_path):
    project = tmp_path / "project"
    peer = tmp_path / "peer"
    for path in [project / ".sc", peer]:
        path.mkdir(parents=True)
    (project / ".sc/sc-compose.toml").write_bytes(b'[allowed_roots]\npeer = "../peer"\n')
    (peer / "main.md.j2").write_bytes(b"Hello {{ name }}")
    return project, peer


@pytest.mark.parametrize("operation", ["compose", "compose_file", "validate", "resolve_template_path", "verify"])
def test_configured_root_is_honoured_by_request_operations(layout, operation):
    project, peer = layout
    request = sc_compose.ComposeRequest(
        project, sc_compose.ComposeMode.file(peer / "main.md.j2"), vars_input={"name": "Ada"}
    )
    if operation == "verify":
        deployed = project / "deployed.md"
        deployed.write_bytes("Hello Ada".encode("utf-8"))
        assert sc_compose.verify(request, deployed).clean
    else:
        result = getattr(sc_compose, operation)(request)
        if operation in ("compose", "compose_file"):
            assert result.rendered_text == "Hello Ada"
        elif operation == "validate":
            assert result.ok
        else:
            assert Path(result.resolved_path) == peer / "main.md.j2"


def test_configured_roots_are_added_to_explicit_policy_for_includes(layout, tmp_path):
    project, peer = layout
    manual = tmp_path / "manual"
    manual.mkdir()
    (manual / "part.md.j2").write_bytes("manual".encode("utf-8"))
    (peer / "main.md.j2").write_bytes("peer\n@<../manual/part.md.j2>\n".encode("utf-8"))
    policy = sc_compose.ComposePolicy(allowed_roots=[manual])
    expanded = sc_compose.expand_includes(peer / "main.md.j2", project, policy)
    assert expanded.text == "peer\nmanual\n"
    assert len(policy.allowed_roots) == 1


def test_config_warning_is_python_warning_and_does_not_break_unrelated_render(layout):
    project, _ = layout
    config = project / ".sc/sc-compose.toml"
    config.write_bytes('[allowed_roots]\ngone = "../gone"\n'.encode("utf-8"))
    (project / "main.md.j2").write_bytes("unchanged".encode("utf-8"))
    with pytest.warns(UserWarning, match="allowed_roots.gone"):
        request = sc_compose.ComposeRequest(project, sc_compose.ComposeMode.file("main.md.j2"))
    assert sc_compose.compose(request).rendered_text == "unchanged"


def test_escape_errors_include_configured_and_skipped_root_sources(layout, tmp_path):
    project, peer = layout
    config = project / ".sc/sc-compose.toml"
    config.write_bytes('[allowed_roots]\npeer = "../peer"\ngone = "../gone"\n'.encode("utf-8"))
    outside = tmp_path / "outside"
    outside.mkdir()
    target = outside / "blocked.md.j2"
    target.write_bytes("blocked".encode("utf-8"))
    with pytest.warns(UserWarning, match="allowed_roots.gone"):
        request = sc_compose.ComposeRequest(project, sc_compose.ComposeMode.file(target))
    original_config = config.read_bytes()
    config.unlink()
    with pytest.raises(sc_compose.ScResolveError) as caught:
        sc_compose.compose(request)
    assert caught.value.code == "ERR_RESOLVE_ESCAPE"
    for value in [str(peer), "peer", "gone", "skipped", str(config)]:
        assert value in caught.value.message

    config.write_bytes(original_config)
    (project / "main.md.j2").write_bytes(f"@<{target.as_posix()}>\n".encode("utf-8"))
    with pytest.warns(UserWarning, match="allowed_roots.gone"):
        with pytest.raises(sc_compose.ScIncludeError) as caught:
            sc_compose.expand_includes(project / "main.md.j2", project)
    assert caught.value.code == "ERR_INCLUDE_ESCAPE"
    for value in [str(peer), "gone", str(config)]:
        assert value in caught.value.message
