# sc-lint runner removal (Phase Z)

**Architect ruling (overrides any row below that keeps template-contracts):** the whole `sc-compose lint` command goes, including `--target template-contracts` (FR-8b retired, commit 0325ecd9; no repository sweep is an sc-compose feature). Delete `crates/sc-compose/src/commands/sc_lint.rs` entirely, the `Lint` variant and `ScLintArgs` in cli/schema.rs, the dispatch arm and `mod sc_lint`, and `template_lint::lint_repository_templates` (l.226) with its traversal helpers. Keep `template_lint::lint_request`/`lint_source` (`validate --lint`). Product Rust removed ≈ 735 + ~200.

Rulings (Rand, 2026-12-13): "We don't add sc-lint to product." "We should just
use sc-lint as a tool." "Only sc-lint-attributes should be referenced."

Rule: Rust code here may reference only the `sc-lint-attributes` crate. Delete
the `sc-compose lint` runner, which wraps the external sc-lint, and its tests.
Keep sc-compose's own template lint:

- `validate --lint` / compose lint: `commands/template_lint.rs::lint_request`,
  called from `commands/compose.rs:136`.
- `lint --target template-contracts`: currently goes through
  `sc_lint.rs::run_local_template_contracts`, which calls
  `template_lint::lint_repository_templates`. It never runs external sc-lint.

CI keeps running sc-lint directly in the existing `test` job (`ci.yml:257`
"Install pinned sc-lint" then `ci.yml:297-298` `just lint full`). This adds no
new action or job.

Checked: no workspace or crate `Cargo.toml` has a dependency on any sc-lint
crate (grep of `Cargo.toml`, `crates/*/Cargo.toml`, `bindings/*/Cargo.toml`).
So no dependency lines need removing. The only Cargo items to remove are the
feature and the `[[test]]` entries listed below.

## File table

| File | Action | Exact items to remove | What remains |
|---|---|---|---|
| `crates/sc-compose/src/commands/sc_lint.rs` (735) | EDIT-OUT, then rename to `template_contracts.rs` or fold into `template_lint.rs` | `ScLintCommand` + descriptor loading (`TARGET_REGISTRY_DIR`, `load`, `descriptor_target`, `command_args`), `run_external_sc_lint`, `find_sc_lint_executable`, `sc_lint_process`, `parse_raw_payload`, `classify_outcome`, `profile_missing_sc_lint_runtime`, `reports_missing_sc_lint_module`, `payload_status`, `normalize_diagnostics`, the external branch of `run_sc_lint`, all of `mod tests` (lines ~536-735; only external-outcome cases) | About 60 lines: `run_local_template_contracts` plus the report/raw-JSON write and `lint_exit_code`. The `lint` command accepts only `--target template-contracts`. |
| `crates/sc-compose/src/commands/template_lint.rs` (651) | KEEP | none | All of it (product template lint) |
| `crates/sc-compose/src/commands/mod.rs` | EDIT-OUT | `pub(crate) mod sc_lint;` (l.8), replaced by the renamed module | module list |
| `crates/sc-compose/src/commands/dispatch.rs` | EDIT-OUT | `use ...sc_lint::run_sc_lint_command` (l.17); the `Lint` arm (l.39) calls the template-contracts runner instead | dispatch |
| `crates/sc-compose/src/cli/schema.rs` | EDIT-OUT | `ScLintArgs` (l.219-226): rename to `LintArgs`. `--target` default `full` becomes `template-contracts` (single allowed value). Remove the "sc-lint" help text. `Lint(ScLintArgs)` (l.27) is renamed. | `lint --target template-contracts --root --json` |
| `crates/sc-compose/Cargo.toml` | EDIT-OUT | `[features] external-lint-cli-tests = []` (l.15-17); all 15 `[[test]]` blocks (l.41-115) | package, deps, lints |
| `crates/sc-compose/tests/sc_lint_check_native.rs` (124) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_check_xwin.rs` (153) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_ci.rs` (235) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_clippy_native.rs` (140) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_clippy_xwin.rs` (165) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_fixture_lockfiles.rs` (38) | DELETE | whole file (auto-discovered test; checks `tests/fixtures/sc-lint` lockfiles) | none |
| `crates/sc-compose/tests/sc_lint_identity_literals.rs` (148) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_line_counts.rs` (103) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_lint_ci.rs` (112) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_lint_fast.rs` (149) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_lint_full.rs` (273) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_runner.rs` (230) | DELETE | whole file (auto-discovered; runner RAII/log-root tests) | none |
| `crates/sc-compose/tests/sc_lint_sc_boundary.rs` (300) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_sc_portability.rs` (96) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_sc_runtime.rs` (123) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/sc_lint_template_contracts.rs` (65) | DELETE | whole file + `[[test]]`. Template-contracts CLI coverage stays in `tests/template_contracts_cli.rs` and `tests/json_cli/o4_templates.rs`. | none |
| `crates/sc-compose/tests/sc_lint_utility_discovery.rs` (40) | DELETE | whole file (auto-discovered) | none |
| `crates/sc-compose/tests/sc_lint_view_findings.rs` (205) | DELETE | whole file + `[[test]]` | none |
| `crates/sc-compose/tests/support/mod.rs` (716) | EDIT-OUT | `CheckedInFixture` (l.48-52), `FakeCargoOptions` (l.55-59) and the `TempFixture` methods that only sc_lint tests use; `installed_sc_lint_path`, `sc_lint_just_root`, `try_sc_lint_just_root`, `try_sc_lint_just_root_in`, `materialize_sc_lint_runtime*` (l.189-352); `write_fake_cargo`, `write_fake_windows_python`, `write_fake_cargo_deny` (l.353-451; used only by sc_lint_* tests) | `TempFixture` core, `sc_compose`, report/fixture helpers |
| `crates/sc-compose/tests/repo_boundaries.rs` (438) | EDIT-OUT | `sc_lint_json` (l.24-43) and tests `sc_lint_version_is_pinned_to_the_bootstrap_contract`, `sc_lint_discovers_repository_and_fixture_roots_without_config_error`, `sc_lint_bootstrap_lock_matches_cargo_metadata_regeneration` (l.45-127). These run the external sc-lint binary. | Boundary-rule tests (l.129-438). Note: `assert_source_boundary_rules` reads `.sc-lint/install.json` with `include_str!` (l.207) for the forbidden-literal list. That is a data file, not sc-lint code, so it may stay. Inlining the one literal is optional. |
| `crates/sc-compose/tests/json_cli/o4_templates.rs` | EDIT-OUT | the copy of `.sc/sc-lint/targets/template-contracts.toml` into the temp root (l.219-225). The trimmed runner no longer loads descriptors. | the template-contracts lint test |
| `crates/sc-compose/tests/cli/templates.rs` | KEEP | none. l.417 asserts on rendered example text ("sc-lint style evidence family"), not runner code. | all |
| `crates/sc-compose/tests/cli/reports.rs`, `tests/json_cli/reports.rs` | KEEP | none. `"sc-lint"` is a report-catalog id fixture string for `reports` commands. | all |
| `crates/sc-compose/src/reporting/report_context.rs`, `src/reporting/publish_manifest/tests.rs` | KEEP | none. These are path strings in report tests (`reports/latest/sc-lint/...`). | all |
| `tests/fixtures/sc-lint/**` (16 dirs, 1766 lines incl. lockfiles) | DELETE | whole tree. Only the sc_lint_* tests and repo_boundaries l.67/95/125 use it. | none |
| `.sc/sc-lint/targets/*.toml` (15 descriptors) | DELETE | all 15. Only `ScLintCommand::load` reads them. After the edit, template-contracts needs no descriptor. | none (records owner may decide on the dir) |
| `justfile` (root) | EDIT-OUT | recipes `ensure-lint-runtime` (l.43-44; materializes runtime for the runner tests), `view` (l.52-53), `check` (l.55-56), `clippy` (l.58-59), `ci` (l.61-62). Each calls `sc-compose lint --target ...`. | `template-contracts` recipe (l.49-50) stays. The `lint` recipe comes from `.sc-lint/justfile` import (l.99). |
| `.github/workflows/ci.yml` | EDIT-OUT | l.271 `cargo test --workspace --features sc-compose/external-lint-cli-tests` becomes `cargo test --workspace` | existing install (l.257) + `just lint full` (l.297-298) |

## Deleted `[[test]]` wrappers: target and direct-run status

Profile `full` is defined in `sc-lint.toml:27` and run by
`ci.yml:298 just lint full` (`.sc-lint/justfile` `lint` recipe, bootstrap
`lint --config sc-lint.toml full`). Its members: fmt, clippy-native,
sc-boundary, sc-portability, sc-runtime, function-length, line-counts,
identity-literals, version-sync, codespell, cargo-deny, cargo-shear,
wheel-tests, check-xwin, clippy-xwin.

| Wrapper | sc-lint target it drove | Already run directly? | Action |
|---|---|---|---|
| `sc_lint_check_native` | `check-native` (`check.native`) | No, not in `full` profile. Superseded by `clippy-native` (`cargo clippy --workspace --all-targets --all-features`), which runs a superset of `cargo check`. | none |
| `sc_lint_check_xwin` | `check-xwin` | Yes: `full` (`sc-lint.toml:27`, defined l.84), `ci.yml:298` | none |
| `sc_lint_ci` | `ci-all` (`ci`) | Equivalent coverage: CI runs `just lint full` and `cargo test --workspace` directly in the same job (`ci.yml:271`, `:298`) | none |
| `sc_lint_clippy_native` | `clippy-native` | Yes: `full`, `ci.yml:298` | none |
| `sc_lint_clippy_xwin` | `clippy-xwin` | Yes: `full`, `ci.yml:298` | none |
| `sc_lint_identity_literals` | `identity-literals` | Yes: `full`, `ci.yml:298` | none |
| `sc_lint_line_counts` | `line-counts` | Yes: `full`, `ci.yml:298` | none |
| `sc_lint_lint_ci` | `lint-ci` (`lint.ci`) | Equivalent: `lint full` is the CI profile run at `ci.yml:298` | none |
| `sc_lint_lint_fast` | `lint-fast` (`lint.fast`) | Subset of `full`; local use `just lint fast` (`.sc-lint/justfile`) | none |
| `sc_lint_lint_full` | `lint-full` (`lint.full`) | Yes: `ci.yml:298 just lint full` | none |
| `sc_lint_sc_boundary` | `sc-boundary` | Yes: `full`, `ci.yml:298` | none |
| `sc_lint_sc_portability` | `sc-portability` | Yes: `full`, `ci.yml:298` | none |
| `sc_lint_sc_runtime` | `sc-runtime` | Yes: `full`, `ci.yml:298` | none |
| `sc_lint_template_contracts` | `template-contracts` (local, not sc-lint) | Kept product feature. Covered by `tests/template_contracts_cli.rs` and `json_cli/o4_templates.rs` under `cargo test --workspace` (`ci.yml:271`). | none |
| `sc_lint_view_findings` | `view-findings` (`view.findings`) | No. It is a report viewer, not a gate. | Optional local recipe in `justfile`: `view: sc-lint view findings --root .`. Nothing is needed in CI. |

Note: these wrappers ran `sc-compose lint --target X` against fixture repos.
They tested the runner's wrapping, not this repository's lint state. Deleting
them loses no gate on this repo, because the real targets already run in CI
through `just lint full`.

No CI additions are needed. The CI edit is to drop
`--features sc-compose/external-lint-cli-tests` at `ci.yml:271`. The justfile
change is to remove the 5 recipes listed above. Optionally replace `view` with
`sc-lint view findings --root .`.

## Line estimates

| Bucket | Lines removed |
|---|---|
| Prod Rust: `sc_lint.rs` non-test (~535 of 735, keeping ~60) + schema/dispatch/mod (~5) | ~480 |
| Test Rust: 18 `tests/sc_lint_*.rs` files | 2,699 |
| Test Rust: `sc_lint.rs` `mod tests` | ~200 |
| Test Rust: `support/mod.rs` sc-lint helpers + fakes | ~275 |
| Test Rust: `repo_boundaries.rs` external sc-lint tests | ~104 |
| Test Rust: `o4_templates.rs` descriptor copy | ~7 |
| Test fixtures: `tests/fixtures/sc-lint/**` | 1,766 |
| Cargo.toml (feature + 15 `[[test]]`) | ~78 |
| `.sc/sc-lint/targets/*.toml` | ~30 |
| justfile recipes | ~15 |

Totals: about 480 lines of product code and about 3,280 lines of test Rust,
plus about 1,890 lines of fixtures and config. Grand total is about 5,650 lines.
