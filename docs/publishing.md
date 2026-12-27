# Publishing and Version Ownership

## Purpose

This repo is the publishing source of truth for the `sc-sha`, `sc-composer`,
and `sc-compose` release family, including the `sc-sha` and `sc-compose`
Python distributions, the `sc-sha-go` module, and the `ScSha` NuGet package.

## Versioning

- The repo uses a single workspace version.
- All published crates in this repo must share that version.
- Release workflows verify that the requested release version matches:
  - workspace version
  - each crate package version
- Python release builds synchronize `bindings/sc-sha-python/pyproject.toml`
  and `bindings/python/pyproject.toml` from the workspace version before wheel
  or sdist builds, then fail on version drift.

## Release Source Of Truth

- Consumer-owned release input: `release/sc-publish-install.json`
- Generated release plans: `release/publish-artifacts.toml` and
  `release/publish-channel-contracts.toml` (do not hand-edit)
- Canonical shared publishing package: `plugins/sc-publish`
- Preflight workflow: `.github/workflows/release-preflight.yml`
- Release workflow: `.github/workflows/release.yml`
- Release gate helper: `.github/scripts/release_artifacts.py` (installed from
  `plugins/sc-publish`)
- Release notes template: `release/RELEASE-NOTES-TEMPLATE.md`
- `winget` setup note: `docs/WINGET_SETUP.md`
- Canonical release guidance: `README.sc-publish.md` and
  `.claude/skills/publishing/SKILL.md`

## Package Contents

GitHub Release archives and package-manager installs ship
`bin/sc-compose` plus `share/sc-compose/examples/...`. At runtime, bundled
examples resolve from `SC_COMPOSE_DATA_DIR/examples/` when set, otherwise from
the install-relative shared-data directory. User template packs instead use
`SC_COMPOSE_TEMPLATE_DIR` or the platform user-data directory; package wrappers
must not set that variable or place user templates in the shared examples root.

`cargo install` installs only the binary. Users who need bundled examples with
that installation method must point `SC_COMPOSE_DATA_DIR` at a copied examples
root.

## Release Secrets And Ownership Checks

### Configured credential fact

The following credentials already exist and are configured in this
repository's GitHub Actions secret locations. They are not local inputs and
agents and reviewers must not ask whether they exist, request their values, or
try to prove their presence from a local checkout.

- `CARGO_REGISTRY_TOKEN` — repository secret used for crates.io publication;
  the publish job runs in the `crates-io` environment.
- `HOMEBREW_TAP_TOKEN` — repository secret for `randlee/homebrew-tap` updates.
- `PYPI_API_TOKEN` — protected `pypi` environment secret for production Python
  uploads.
- `TEST_PYPI_API_TOKEN` — protected `testpypi` environment secret for Python
  rehearsal uploads.
- `WINGET_GITHUB_TOKEN` — repository secret for automated winget submission.
- `SCOOP_BUCKET_TOKEN` — repository secret for Scoop bucket-manifest updates.

`.github/workflows/release-preflight.yml` is the authoritative release-time
verification mechanism. It checks the manifest-declared repository-secret
bindings, protected-environment secret metadata, required environments, and
applicable credential liveness without exposing credential values. A local or
code-review environment cannot inspect GitHub Actions secrets; that boundary
is not evidence that a configured credential is absent. For a real release,
record the workflow's sanitized result instead of creating a manual
secret-existence blocker.

Manual verification steps:

- verify crate owners:
  - `cargo owner --list sc-sha`
  - `cargo owner --list sc-composer`
  - `cargo owner --list sc-compose`
- verify the target version is unpublished before tagging:
  - `python3 .github/scripts/release_artifacts.py check-version-unpublished --manifest release/publish-artifacts.toml --version <X.Y.Z>`

## ScSha on NuGet

The first version, `ScSha 1.11.0-preview.1`, was uploaded to NuGet by hand by
Rand. Later versions use `.github/workflows/nuget-publish.yml`; no first-upload
or account setup is performed by that workflow.

Configure trusted publishing after the package exists. The owner creates a
NuGet trusted publishing policy with these fields:

- Repository: `randlee/sc-compose`
- Workflow: `nuget-publish.yml`
- Environment: `nuget`

The GitHub environment `nuget` needs the secret `NUGET_USER`, containing the
NuGet account profile name. This is a username, not a stored API key.
The workflow uses [NuGet/login](https://github.com/NuGet/login) with GitHub OIDC
to obtain a short-lived key for the publish step. No long-lived NuGet API key
is stored. Account, environment and policy creation remain owner setup work.

For a later published GitHub Release, dispatch on that release's tag:

```sh
gh workflow run nuget-publish.yml --ref v<version> -f tag=v<version>
```

The run refuses a branch ref, a mismatched workspace version, a missing release
or a draft release. It calls `csharp-package.yml` to build and test all six
native targets in that same run. The three Windows x64 vector runs and the
other five targets must succeed before the publish job can start; there is no
conditional or error-tolerant path around them. The package downloaded by the
publish job is that run's sole `scsha-nupkg` artifact. Repeating publication is
safe because `dotnet nuget push` uses `--skip-duplicate`.

Unlike retained GitHub Release artifacts in other channels, ScSha is rebuilt
and tested in the publishing run, as required by FR-25.5. Release Preflight
also calls the six-platform C# package workflow before release approval.

## Next-Release Outputs And Channels

| Output | Destination | Current release content |
| --- | --- | --- |
| Rust crates | crates.io | `sc-sha`, `sc-composer`, `sc-composer-beads`, `sc-compose-config`, `sc-compose-packs`, `sc-compose-reports`, and `sc-compose`, in dependency order. `sc-error` is published from [its own repository](https://github.com/randlee/sc-error). |
| Python distributions | TestPyPI rehearsal, then PyPI | `sc-sha`, `sc-compose`, and `sc-composer-beads`; each ships one sdist and wheels for Linux, macOS, and Windows. |
| CLI archives | GitHub Release | `sc-compose` archives for Linux x86_64 and arm64, macOS arm64 and x86_64, and Windows x86_64 (MSVC and GNU) and arm64 (MSVC); each includes bundled examples. |
| Go module | `github.com/randlee/sc-compose/bindings/sc-sha-go` | Tags use `bindings/sc-sha-go/v<version>` and bundle a matching static CGo library for Linux, macOS, and Windows, each on amd64 and arm64. |
| C# package | NuGet | `ScSha` for `netstandard2.1` and `net10.0`, with native libraries for all six supported targets. |
| macOS/Linux package manager | `randlee/homebrew-tap` | Homebrew formula `sc-compose`. |
| Windows package manager | `randlee/scoop-bucket` | Scoop manifest `sc-compose.json`. |
| Windows package manager | `microsoft/winget-pkgs` | Winget package `randlee.sc-compose`. |

Run a staged TestPyPI or `workflow_dispatch` rehearsal before treating the
Python path as production-ready. It must prove wheel and single-sdist builds,
the upload, and GitHub Release attachment behavior. The first Winget release
requires a one-time manual submission; later releases use the workflow.

The released Go consumer bundle selects its matching library from
`native/<rust-target>/`; it does not require a Cargo checkout, `go generate`,
`LD_LIBRARY_PATH`, or a system Rust installation.
