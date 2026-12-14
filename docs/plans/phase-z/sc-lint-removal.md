# Z1.19 — remove sc-lint from the product

Rand 2026-12-13: "We don't add sc-lint to product." "I question why we are writing sc-lint rust code at all. We should just use sc-lint as a tool." "Only sc-lint-attributes should be referenced." The sc-lint runner goes (`--target`, descriptors, wrappers). The `lint` subcommand stays, redefined as `sc-compose lint <template>` by Z1.20 (Rand 2026-12-13: "yes i would expect sc-compost lint <template> to lint templates") (FR-8b retired, 0325ecd9; no repository sweep is an sc-compose feature; decision bead comp-phase-z.8 moot). `validate --lint` stays (`template_lint::lint_request`, `lint_source`).

## Delete
- `crates/sc-compose/src/commands/sc_lint.rs` (whole file, incl. `run_local_template_contracts`).
- 18 test files `crates/sc-compose/tests/sc_lint_*.rs`.
- `crates/sc-compose/tests/fixtures/sc-lint/**`.
- `.sc/sc-lint/targets/*.toml` (runner-only descriptors, incl. `template-contracts.toml`).

## Edit out
- `commands/mod.rs` `mod sc_lint`; `cli/schema.rs` `ScLintArgs` `--target`; the `Lint` arm is re-pointed by Z1.20.
- `commands/template_lint.rs`: only the `SC_COMPOSE_TEMPLATE_CONTRACTS_SCOPE` code (l.376). `lint_repository_templates` stays: it is the existing sweep behind `sc-compose lint` (Z1.20).
- `crates/sc-compose/Cargo.toml`: `external-lint-cli-tests` feature (l.15-17) and 15 `[[test]]` blocks (l.41-115).
- `tests/support/mod.rs` sc-lint helpers and fake cargo/python/deny writers (~l.189-451); `tests/repo_boundaries.rs` external-sc-lint tests (l.24-127); `tests/json_cli/o4_templates.rs` descriptor copy and lint test (l.219-225).
- `justfile`: recipes `ensure-lint-runtime`, `template-contracts`, `view`, `check`, `clippy`, `ci` (l.43-62), all of which call `sc-compose lint`.
- `sc-lint.toml:8` identity-literals: drop the `SC_COMPOSE_TEMPLATE_CONTRACTS_SCOPE` entry.
- `.github/workflows/ci.yml:271`: plain `cargo test --workspace` (same job; no new action).
- `.github/scripts/tests/test_sc_lint_ci_order.py`: stop looking for `sc-compose/external-lint-cli-tests`; assert the `setup-sc-lint-managed` step runs before `just lint full`.

## Kept
Report-catalog id strings `"sc-lint"` in report fixtures/tests (`cli/reports.rs`, `json_cli/reports.rs`, `report_context.rs`, `publish_manifest/tests.rs`) and example text at `cli/templates.rs:417` are data, not references to the tool.

## CI
`ci.yml:257` installs pinned sc-lint; `ci.yml:298` runs `just lint full` (check-xwin, clippy-native/xwin, identity-literals, line-counts, sc-boundary, sc-portability, sc-runtime). No target loses coverage: the wrappers tested the runner against fixtures, not this repo.

## Done when
No Rust source or Cargo manifest references sc-lint except `sc-lint-attributes` (report-id fixture strings excluded); `sc-compose lint --target ...` is a usage error (FR-7b) until Z1.20 adds `lint <template>`; `just lint full` and CI pass.

## Lines
Production −735 (sc_lint.rs; the template sweep stays for `sc-compose lint`); tests/fixtures/descriptors/justfile ≈ −5,000.
