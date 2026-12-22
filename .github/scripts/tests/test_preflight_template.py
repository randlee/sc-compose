"""Strict rendering of the packaged preflight assignment."""

import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

import sc_compose


PACKAGE_ROOT = next(
    path for path in Path(__file__).resolve().parents if (path / "install.py").is_file()
)


class PreflightTemplateTests(unittest.TestCase):
    def test_optional_published_channels_strict_render(self) -> None:
        context = {
            "task_id": "preflight",
            "recipient": "lead",
            "release_version": "1.2.3",
            "candidate_ref": "release/1.2.3",
            "candidate_commit": "abc123",
            "starting_state": "release",
            "preflight_stage": "readiness",
            "worktree_path": "/tmp/worktree",
            "branch": "release/1.2.3",
            "manifest_path": "release/publish-artifacts.toml",
        }
        for value in (None, "", "crates_io"):
            with self.subTest(value=value):
                variables = dict(context)
                if value is not None:
                    variables["already_published_channels"] = value
                request = sc_compose.ComposeRequest.create(
                    root=PACKAGE_ROOT,
                    mode=sc_compose.ComposeMode.file(
                        ".claude/skills/publishing/preflight.xml.j2"
                    ),
                    vars_input=variables,
                    policy=sc_compose.ComposePolicy.create(strict_undeclared_variables=True),
                )
                result = sc_compose.compose_file(request)
                self.assertNotIsInstance(result, sc_compose.ScError)
                document = ET.fromstring(result.rendered_text)
                self.assertEqual(
                    document.findtext("release/already-published-channels") or "",
                    value or "",
                )
        del context["recipient"]
        request = sc_compose.ComposeRequest.create(
            root=PACKAGE_ROOT,
            mode=sc_compose.ComposeMode.file(
                ".claude/skills/publishing/preflight.xml.j2"
            ),
            vars_input=context,
            policy=sc_compose.ComposePolicy.create(strict_undeclared_variables=True),
        )
        result = sc_compose.compose_file(request)
        self.assertIsInstance(result, sc_compose.ScError)
        self.assertEqual(result.code, "ERR_VAL_MISSING_REQUIRED")
