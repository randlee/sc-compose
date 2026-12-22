#!/usr/bin/env python3
"""Controlled checks for the release hook's prebuilt Rust LLVM tools."""
from __future__ import annotations

import hashlib
import importlib.util
import io
import os
from pathlib import Path
import tempfile
import unittest
import zipfile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[3]
SPEC = importlib.util.spec_from_file_location("go_native_build", ROOT / "release/go-native-build.py")
hook = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(hook)
TOOLS = ("llvm-ar", "llvm-objcopy", "llvm-readobj")
COMMANDS = [
    ["rustup", "component", "add", "llvm-tools"],
    ["rustc", "-vV"],
    ["rustc", "--print", "sysroot"],
]


class NativeReleaseSetupTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.path_file = self.root / "github-path"
        self.commands = []
        environment = patch.dict(os.environ, {"GITHUB_PATH": str(self.path_file)})
        environment.start()
        self.addCleanup(environment.stop)
        external = patch.object(hook.subprocess, "run", side_effect=AssertionError("uncontrolled subprocess"))
        external.start()
        self.addCleanup(external.stop)
        network = patch.object(hook.urllib.request, "urlopen", side_effect=AssertionError("uncontrolled download"))
        network.start()
        self.addCleanup(network.stop)

    def configure_host(self, host):
        sysroot = self.root / host
        tools = sysroot / "lib" / "rustlib" / host / "bin"
        tools.mkdir(parents=True)
        suffix = ".exe" if "windows" in host else ""
        for name in TOOLS:
            (tools / (name + suffix)).write_text("controlled tool fixture", encoding="utf-8")

        def run(argv):
            self.commands.append(argv)
            if argv == COMMANDS[0]:
                return ""
            if argv == COMMANDS[1]:
                return f"rustc 1.98.1\nhost: {host}\nrelease: 1.98.1"
            if argv == COMMANDS[2]:
                return str(sysroot)
            self.fail(f"unexpected external command: {argv}")

        return tools, run

    def test_installs_exact_component_and_returns_host_sysroot_tools(self):
        tools, run = self.configure_host("x86_64-unknown-linux-gnu")
        with patch.object(hook, "run", run):
            self.assertEqual(hook.rust_llvm_tools(), tools)
        self.assertEqual(self.commands, COMMANDS)

    def test_windows_host_requires_exe_tools_and_advertises_the_directory(self):
        tools, run = self.configure_host("x86_64-pc-windows-msvc")
        with patch.object(hook, "run", run):
            hook.prepare("x86_64-pc-windows-gnu")
        self.assertEqual(self.commands, COMMANDS)
        self.assertEqual(self.path_file.read_text(encoding="utf-8"), str(tools) + "\n")

    def test_each_missing_tool_refuses_before_writing_github_path(self):
        tools, run = self.configure_host("aarch64-apple-darwin")
        for name in TOOLS:
            with self.subTest(tool=name):
                missing = tools / name
                missing.unlink()
                with patch.object(hook, "run", run):
                    with self.assertRaisesRegex(ValueError, f"missing {name}"):
                        hook.prepare("aarch64-apple-darwin")
                self.assertFalse(self.path_file.exists())
                missing.write_text("controlled tool fixture", encoding="utf-8")

    def test_prepare_never_uses_host_package_managers(self):
        for host, target in [
            ("x86_64-unknown-linux-gnu", "x86_64-unknown-linux-gnu"),
            ("aarch64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"),
            ("aarch64-apple-darwin", "aarch64-apple-darwin"),
            ("x86_64-apple-darwin", "x86_64-apple-darwin"),
            ("x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"),
        ]:
            with self.subTest(host=host, target=target):
                tools, run = self.configure_host(host)
                self.commands.clear()
                self.path_file.unlink(missing_ok=True)
                with patch.object(hook, "run", run):
                    hook.prepare(target)
                self.assertEqual(self.commands, COMMANDS)
                self.assertFalse({"brew", "choco", "apt-get"}.intersection(
                    word for command in self.commands for word in command
                ))
                self.assertEqual(self.path_file.read_text(encoding="utf-8"), str(tools) + "\n")


    def mingw_fixture(self):
        name = f"llvm-mingw-{hook.LLVM_MINGW_TAG}-ucrt-aarch64"
        payload = io.BytesIO()
        with zipfile.ZipFile(payload, "w") as archive:
            entry = zipfile.ZipInfo(f"{name}/bin/llvm-ar.exe", date_time=(1980, 1, 1, 0, 0, 0))
            archive.writestr(entry, b"controlled LLVM-MinGW fixture")
        return name, payload.getvalue()

    def test_real_gnullvm_digest_pin_is_lowercase_sha256(self):
        self.assertEqual(len(hook.LLVM_MINGW_SHA256), 64)
        self.assertRegex(hook.LLVM_MINGW_SHA256, r"^[0-9a-f]{64}$")

    def test_gnullvm_digest_mismatch_refuses_before_extracting_or_advertising(self):
        name, payload = self.mingw_fixture()
        env_file = self.root / "github-env"
        with patch.dict(os.environ, {"RUNNER_TEMP": str(self.root), "GITHUB_ENV": str(env_file)}):
            with patch.object(hook.urllib.request, "urlopen", return_value=io.BytesIO(payload)) as download:
                with patch.object(hook, "run") as command:
                    with self.assertRaisesRegex(ValueError, "digest mismatch"):
                        hook.prepare("aarch64-pc-windows-gnullvm")
                    command.assert_not_called()
        self.assertEqual((self.root / (name + ".zip")).read_bytes(), payload)
        self.assertFalse((self.root / "llvm-mingw").exists())
        self.assertFalse(self.path_file.exists())
        self.assertFalse(env_file.exists())
        download.assert_called_once()

    def test_verified_gnullvm_archive_sets_only_its_pinned_toolchain(self):
        name, payload = self.mingw_fixture()
        env_file = self.root / "github-env"
        expected_url = (
            f"https://github.com/mstorsjo/llvm-mingw/releases/download/"
            f"{hook.LLVM_MINGW_TAG}/{name}.zip"
        )
        with patch.dict(os.environ, {"RUNNER_TEMP": str(self.root), "GITHUB_ENV": str(env_file)}):
            with patch.object(hook, "LLVM_MINGW_SHA256", hashlib.sha256(payload).hexdigest()):
                with patch.object(hook.urllib.request, "urlopen", return_value=io.BytesIO(payload)) as download:
                    with patch.object(hook, "run") as command:
                        hook.prepare("aarch64-pc-windows-gnullvm")
                        command.assert_not_called()
        tools = self.root / "llvm-mingw" / name / "bin"
        self.assertEqual((tools / "llvm-ar.exe").read_bytes(), b"controlled LLVM-MinGW fixture")
        self.assertEqual(self.path_file.read_text(encoding="utf-8"), str(tools) + "\n")
        self.assertEqual(env_file.read_text(encoding="utf-8"), (
            "CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER=aarch64-w64-mingw32-clang\n"
            "CC=aarch64-w64-mingw32-clang\n"
        ))
        download.assert_called_once_with(expected_url, timeout=120)


if __name__ == "__main__":
    unittest.main()
