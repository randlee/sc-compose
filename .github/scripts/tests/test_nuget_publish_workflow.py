"""Structural checks for the success-only NuGet publication path; no upload runs."""

from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[3]


def workflows():
    publish = yaml.safe_load((ROOT / ".github/workflows/nuget-publish.yml").read_text())
    package = yaml.safe_load((ROOT / ".github/workflows/csharp-package.yml").read_text())
    return publish, package


def test_publish_waits_for_the_six_platform_package_vectors():
    publish, package = workflows()
    jobs = publish["jobs"]
    assert jobs["package"]["needs"] == "check"
    assert jobs["package"]["uses"] == "./.github/workflows/csharp-package.yml"
    assert jobs["publish"]["needs"] == "package"
    assert package["jobs"]["pack"]["needs"] == "native"
    vectors = package["jobs"]["vectors"]
    assert vectors["needs"] == "pack"
    rows = vectors["strategy"]["matrix"]["include"]
    assert {row["rid"] for row in rows} == {
        "win-x64", "win-arm64", "linux-x64", "linux-arm64", "osx-x64", "osx-arm64"
    }
    assert next(row for row in rows if row["rid"] == "win-x64")["runner"] == "windows-latest"
    assert vectors["defaults"]["run"]["shell"] == "bash"
    names = {
        "Package vectors net10.0",
        "Package vectors Native AOT",
        "Project vectors netstandard2.1 with packaged native library",
    }
    runs = [step for step in vectors["steps"] if step.get("name") in names]
    assert len(runs) == 3
    assert {step["name"] for step in runs} == names
    assert all("run" in step and step.get("shell", "bash") == "bash" for step in runs)


def test_no_job_or_step_can_bypass_the_publish_success_path():
    publish, package = workflows()
    jobs = [publish["jobs"][name] for name in ("check", "package", "publish")]
    jobs += [package["jobs"][name] for name in ("native", "pack", "vectors")]
    for job in jobs:
        assert "if" not in job
        assert "continue-on-error" not in job
        for step in job.get("steps", []):
            assert "continue-on-error" not in step


def test_dispatch_and_trusted_login_are_scoped_to_nuget():
    publish, _ = workflows()
    assert publish["name"] == "NuGet Publish"
    assert set(publish[True]) == {"workflow_dispatch"}
    assert publish[True]["workflow_dispatch"]["inputs"]["tag"]["required"] is True
    job = publish["jobs"]["publish"]
    assert job["environment"] == "nuget"
    assert job["permissions"] == {"id-token": "write", "contents": "read"}
    login = next(step for step in job["steps"] if step.get("id") == "login")
    assert login["uses"] == "NuGet/login@v1"
    assert login["with"] == {"user": "${{ secrets.NUGET_USER }}"}
    artifact = next(step for step in job["steps"] if step.get("uses") == "actions/download-artifact@v4")
    assert artifact["with"]["name"] == "scsha-nupkg"
    push = next(step for step in job["steps"] if "dotnet nuget push" in step.get("run", ""))
    assert push["env"]["NUGET_API_KEY"] == "${{ steps.login.outputs.NUGET_API_KEY }}"
    for required in ('test "${#packages[@]}" -eq 1', "--skip-duplicate", "https://api.nuget.org/v3/index.json"):
        assert required in push["run"]
