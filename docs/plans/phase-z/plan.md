# Phase Z plan (draft for review; nothing poured)

Target: `.sc/hexide/context.md`. Every wave = one stacked PR + CI + aggressive wave-end before the next pour.
Each dev bead: files, functions, end state, spec test (fails on base), line delta. Message wording is never asserted.

## Wave 0 — records (plan branch, lands before any code)

Resolves every conflict found in the records scan:

| # | Change |
|---|---|
| R1 | FR-24.2 / FR-24.24: byte parity covers rendered output only (stdout/`--output`); diagnostics, messages and `--json` envelopes excluded. |
| R2 | architecture.md:2075 — `message` is not contract; tests assert codes/fields |
| R3 | Dependency rules: CLAUDE.md + `boundaries/*.toml` only; delete architecture §3.8 lists and §3.3/§3.7 dup sentences; add sc-observability to cli-facade.toml; python-adapter forbidden edges per CLAUDE.md rule 4 |
| R4 | ADR-0027 status "implementation phase Z wave 1"; context.md Config row "(planned)" until it lands. |
| R5 | architecture §3.2 rewritten: CLI = arg parsing, dispatch, formatting, exit mapping, observability wiring, help. Ownership table (R9) replaces the CLI feature list; arch:740/1036 (template-init), §15a reports, ADR-0017 sc-lint runner, FR-8b template-contracts updated to name library owners |
| R6 | Exit codes: FR-7b only; delete architecture.md:1831-1835 and registry restatement |
| R7 | ADR-0021 code table deleted → registry; registry scope sentence covers all prefixes; dup sc-lint section removed; "new codes update architecture.md" rule removed |
| R8 | phase-v anchors.md header: historical, non-binding; ANC-034 retired (ADR-0025 3.9 stands) |
| R9 | New architecture section: CLI command/flag → owning crate::fn → wheel fn → parity test (one table, the only copy) |
| R10 | New FR: every CLI command/option is reachable from a wheel through a library call; CLI-only exceptions listed by name (`help`, `reference`, `observability-health`). context.md cites it instead of ADR-0009 |
| R11 | requirements §3: contract definition and the "thin" definition (ANC-003 check); product scope = context.md layers; project-plan.md:7-10 and arch:57 reduced to links |
| R12 | `boundaries/planning.toml` kept: the sc-lint boundary check reads it |

## Wave 1 — cleanup (CLI logic into libraries, wheel parity)

| Bead | Module | Work | Est. Δ |
|---|---|---|---|
| Z1.1 | sc-composer | Custom-delimiter render as library fn (`compose_render.rs:127-410` → sc-composer); delete CLI's builtin-context rebuild (uses `validation/state.rs`) | CLI −285, lib +120 |
| Z1.2 | sc-composer | Var-file decode/validate (`var_file*.rs`) + var precedence/env-prefix (`render_request/vars.rs`) into library; wheel uses same path (fixes divergent YAML merge-key/int checks) | CLI −630, lib +450, py −20 |
| Z1.3 | sc-composer | `validate --check-render` report, `--lint` analyzer, `verify --against/--builtin-var`, output-path derivation, init planning (`workspace.rs:85-112` dup) into library | CLI −430, lib +300 |
| Z1.4 | sc-composer | template-init into library (`template_init.rs:173-441`) | CLI −270, lib +250 |
| Z1.5 | sc-composer-beads | Direct-form pour resolution (`bead.rs:186-635`) into library; delete dup `\\?\` strip (`bead.rs:243-259`) | CLI −450, lib +380 |
| Z1.6 | new crate sc-compose-packs | Template/example packs (`template_store.rs`, `commands/templates.rs`, `examples`) | CLI −700, lib +650 |
| Z1.7 | new production crate sc-compose-reports (Rand 2026-12-13 15:10: 'reports are part of product they stay.') | Reports subsystem `reporting/*` and `commands/reports/*` logic move into the crate; shipped `reports` commands stay as thin CLI adapters. The sc-lint runner is deleted by Z1.19, not moved | CLI −2,600, lib +2,400 |
| Z1.8 | sc-compose-config | Build crate fresh per ADR-0027 + boundary file + edges (not phase-y's) | +~450 |
| Z1.9 | bindings/python, beads-python | Expose Z1.1–Z1.8 in wheels; parity test per R9 row | py +~400 |
| Z1.10 | all tests | Per `test-pins.md`: drop 148 wording pins (~450 lines), rewrite 91 to codes/`--json` fields (~190), keep 83 (rendered output, record-stated, crash/security guards) | tests −~450 |

Z1.1–Z1.5 run in parallel (different files); Z1.6/Z1.7 parallel; Z1.9 after its library bead. Net production lines: CLI ~−6,100 (incl. Z1.19 sc-lint removal −735), libraries ~+5,000, wheel ~+615 (Z1.9a–e); duplicates removed: 5.

| Z1.9a–e | python | Wheel parity split per library (composer, beads, packs, reports, config); signatures and PT ids in architecture.md 'CLI feature ownership'; each depends only on its library bead | +155/+30/+145/+220/+65 |
| Z1.20 | sc-compose, python | `sc-compose lint [template...]` routes to the existing template lint (named → `validate --lint` analyzer; none → existing repo sweep); wheel `sc_compose.lint_templates` mirrors it (PT-031). No new lint logic; regenerate cli-reference.md (scripts/generate_cli_reference.py --write). After Z1.19, Z1.3, Z1.9a | CLI ±~20, py +~30 |
| Z1.19 | sc-compose | Remove the sc-lint runner and every sc-lint reference except sc-lint-attributes (Rand 15:07, 15:09); inventory in sc-lint-removal.md; release note in CHANGELOG | CLI −735; tests/fixtures ≈ −5,000 |

Wave 1 rule (ANC-009, ANC-002): behaviour-preserving moves and removals; contract tests unchanged. Defects found go to Z3.3.
Order: Z0 records → Z1.10 (pins keyed to develop lines) → Z1.1 → Z1.3 → Z1.7; Z1.8 → Z1.6; Z1.11/Z1.12 after Z1.1–Z1.4; Z1.16 after Z1.1, Z1.2, Z1.3, Z1.5, Z1.6, Z1.7, Z1.8, Z1.19. Z1.3 and Z1.6 after Z1.19 (shared template_lint.rs, mod.rs, dispatch.rs, schema.rs).
Lint gate: every wave-1 bead is done only when `just lint full` passes. sc-lint.toml:8 identity-literals pins move with the code: Z1.8 repoints SC_COMPOSE_DATA_DIR / SC_COMPOSE_TEMPLATE_DIR to their new home in sc-compose-config (Z1.6 if any stay in packs); Z1.19 drops SC_COMPOSE_TEMPLATE_CONTRACTS_SCOPE; Z1.3 has no pinned literal left after Z1.19.
Wave-ends: each wave is poured with its hexide-wave formula and closed by an aggressive hexide-wave-end (reviewers + quality-mgr + triage); wave N+1 is poured only after wave N's wave-end. Bead edges: every wave-2 dev bead depends on every wave-1 dev bead, every wave-3 bead on every wave-2 bead; review beads block no later dev bead (plan check C14). Wave 0's record check is in bead Z0.
Z1.10 counts (from test-pins.md): DROP 149 (tests −440), REWRITE 90 (≈180 lines changed, net ±0), KEEP 75 (8 rows in tests/sc_lint_*.rs removed: Z1.19 deletes those files); sc-sha's 10 rows are in scope.

### Wave 1 — redundant-code cleanup (wave-6/7 aggressive findings mapped to develop)

| Bead | Module | Est. |
|---|---|---|
| Z1.11 one extraction pipeline | sc-composer | −680 |
| Z1.12 errors, frontmatter, lexer | sc-composer | −280 |
| Z1.13 include/resolver/composer/validation internals (after Z1.1, Z1.3) | sc-composer | −170 |
| Z1.14 execute/request/contract/errors/pour (after Z1.5) | sc-composer-beads | −215 |
| Z1.15 graph/runner/render/snapshot (after Z1.14, Z1.5) | sc-composer-beads | −380 |
| Z1.16 CLI observability, dups (per-command `--json` kept; global `--json` moved to Z3.5) (after Z1.2, Z1.3, Z1.7) | sc-compose | −275 |
| Z1.17 bindings/python internals (after Z1.9) | python | −145 |
| Z1.18 beads-python internals (after Z1.9, Z1.14) | beads-python | −135 |
| Additions folded into Z1.1–Z1.9 | various | −750 |

Total ≈ −3,030 net production lines (reviewer estimates, upper bounds). Defects found in the sweep → Z3.3. Five unrecorded owner questions (mimalloc, report-catalog, `--id`, template-contracts scope env, subprocess deadlines) are decision beads under comp-phase-z, out of scope until decided.

## Wave 2 — trusted fixes (re-applied by hand, baseline-failing tests)

| Bead | Defect | Note |
|---|---|---|
| Z2.1 cwii.3 | global `--var` before `--pass` without `--all` silently dropped | exit 3 / ERR_CONFIG_PARSE |
| Z2.2 8v1pq | `bd where` failure loses cause | code → BEADS_WHERE_FAILED (registry-existing) |
| Z2.3 u7md | wheel extract filter error names wrong field | |
| Z2.4 u8qp | graph-revision error uses direct-pour variant | code → BEADS_REQUEST_DESERIALIZATION_FAILED |
| Z2.5 | flaky redesigns k4cu, l8m9, pf55, 7hr3e, d1s0 | deterministic, no sleeps |

## Wave 3 — open defects still applying after cleanup

Quirks Q1, Q5, Q6, Q8, Q10, Q11 (fix); Q2, Q3, Q7 (remove); Q4 remove; Q9 fix (`--json` cause + hints). Remaining open phase-y finding beads re-triaged against wave-1 head.

## Rand rulings (2026-12-13, all approved)
1. R1 FR-24.2/24.24 scope; 2. sc-compose-config from scratch; 3. sc-compose-packs crate; 4. reports are product; sc-lint runner removed; `sc-compose lint [template...]` routes to existing template lint, exposed in the wheel; `validate --lint` kept; 5. Q4 = A, Q9 = A; 6. FR-24.24 carve-outs (bd post-spawn failure code, `--json` cause/hints, `--json` any position) and FR-24.2 exceptions (Z2.1 if applicable, non-UTF-8 wheel paths) — recorded in requirements.md; 7. decision beads .5/.6/.7/.9 out of phase Z; 8. anchors ANC-001..009 locked.

## Q table (wave 3; verified on develop)

| Q | Where | End state | Spec test | Bead |
|---|---|---|---|---|
| Q1 fix | `extract/yaml.rs:match_yaml:367-371` vs json.rs:179-181, toml.rs:162-164 | string placeholder rendered as a typed value → `ERR_EXTRACT_<FMT>_SHAPE_MISMATCH` in every format | `extract/tests.rs::string_placeholder_rendered_as_typed_value_is_shape_mismatch_in_every_format` | Z3.1 |
| Q2 remove | json.rs:185-190, yaml.rs:378-383 null arms | fall through to generic shape-mismatch arm | `null_mismatch_uses_generic_shape_mismatch_code` | Z3.2 |
| Q3 remove | toml.rs:match_toml_array:191-198 | one length branch | `toml_array_length_mismatch_has_one_code` | Z3.2 |
| Q4 remove (default A, **approved**) | json.rs:104-108, yaml.rs:297-303, toml.rs:93-99, raw.rs:85-99, xml.rs:154-171 | one shared evidence-ratio confidence rule (the XML rule) | `same_evidence_gives_same_confidence_across_formats` | Z3.4 |
| Q5 fix | raw.rs:raw_error:131-138 | `ERR_EXTRACT_RAW_STATIC_MISMATCH` (registry row added in wave 0) | `raw::tests::raw_static_mismatch_uses_static_mismatch_code` | Z3.1 |
| Q6 fix | raw.rs:140-142; map_raw_text_error json.rs:307-322, yaml.rs:566, toml.rs:348; dead `ambiguity` branch (raw_text.rs:47) | adjacency → `ERR_EXTRACT_AMBIGUOUS` everywhere; `*_AMBIGUOUS` only for repeated paths; dead field deleted | `adjacent_placeholders_are_err_extract_ambiguous_in_every_format` | Z3.1 |
| Q7 remove | extract/error.rs:111-164 hard-coded XML hints; Display :270-285 | caller supplies hint; one `{code}: {message}` Display arm | `invalid_request_display_has_code_prefix`, `extract_error_hints_are_supplied_by_caller` | Z3.2 |
| Q8 fix | sc-compose commands/extract.rs:71-107 drops source | library error kept as source; text shows cause | `tests/cli/extract.rs::extract_error_text_includes_library_cause` | Z3.1 |
| Q9 fix (default A, **approved**) | main.rs:print_json_error:143-155 | optional `cause` chain and `hints[]` in `--json` error envelope | `json_error_envelope_carries_cause_and_hints` | Z3.4 |
| Q10 fix | sc-composer-beads execute.rs:validate_request:473-487 | working-directory failure keeps `BEADS_TEMPLATE_PATH_INVALID`, names the working directory and carries the io::Error source (code unchanged → inside FR-24.24 contract) | `validate_request_reports_working_directory_failure_with_io_cause` | Z3.1 |
| Q11 fix | runner.rs:run_bounded:104-163; execute.rs:803-806; graph.rs:593-596 | spawn failure only → `BdUnavailable`; post-spawn capture failure → typed error with cause (new code; FR-24.24 carve-out item 2) | `capture_failure_after_spawn_is_not_bd_unavailable` | Z3.1 |

## FR-24.24 / FR-24.2 placement (items for Rand)

FR-24.24 = v1.7.0 (f4fda4b9) functions reachable with `--render-by bd`; FR-24.2 = schema-less render.

| Bead | Placement |
|---|---|
| Z2.1 cwii.3 | Outside FR-24.24. Inside FR-24.2 only if v1.7.0 also silently dropped; dev confirms at f4fda4b9 first. If yes, approved-exceptions entry: global `--var`/`--var-file` before `--pass` without `--all` → exit 3 `ERR_CONFIG_PARSE` (was exit 0). **Rand approval item 1** |
| Z2.2 8v1pq | Outside both: direct pour absent in v1.7.0 |
| Z2.4 u8qp | Outside both: `execute_graph_revision*` absent in v1.7.0. Code: `BEADS_REQUEST_DESERIALIZATION_FAILED` (registry: "wrong shape") |
| Z3.1 Q1/Q5/Q6/Q8 | Outside: extract has no `--render-by` |
| Z3.1 Q10 | Outside: code unchanged, cause added (wording not covered) |
| Z3.1 Q11 | Inside FR-24.24. Carve-out: "a bd capture/wait failure after a successful spawn is reported as `<new code>` with its cause (v1.7.0: `BEADS_BD_UNAVAILABLE`)". **Rand approval item 2** |
| Z3.2 | Outside: extract-only; messages/hints/confidence value |
| Z3.4 Q9 | Inside FR-24.2/FR-24.24 (additive). Carve-out: "`--json` error envelopes may carry optional `cause` and `hints[]`; every v1.7.0 field keeps name, type, presence". **Rand approval item 3 (with Q9)** |
| Z3.5 global `--json` (moved from Z1.16) | Inside FR-24.24 narrowly: `sc-compose --json bead …` was a usage error in v1.7.0. Carve-out: "`--json` accepted in any position; invocations v1.7.0 rejected only for `--json` placement are not covered". **Rand approval item 4** |
| Z1.17 | Outside: no path-type change in wave 1 (moved to Z3.3) |
| Z3.3 non-UTF-8 wheel paths | Inside FR-24.2 if adopted: "non-UTF-8 path arguments accepted instead of `UnicodeEncodeError`; rendered bytes unchanged". **Rand approval item 5** |
| Z1.19 sc-lint removal | Outside: `sc-compose lint` runner is not a rendering function; release note entry (Rand ruling 2026-12-13) |

## GitHub issues (Rand 2026-12-13: "1148 and most gh issues were to be addressed")

Each fix bead starts with a test that fails on develop; each issue closes when its bead lands.

| Issue | Bead | Work |
|---|---|---|
| #1144 final newline dropped | Z3.3 | `assemble_output` keeps the template's trailing newline (composer.rs:526) |
| #998 `--output` also prints to stdout | Z3.3 | text mode writes only the file |
| #818 frontmatter-init relative `--file` | Z3.3 | resolve against cwd like `validate` |
| #615 missing `.beads/formulas/` | Z3.3 | create it, or pour the rendered formula by path |
| #240 ERR_CONFIG_PARSE no path/line/column | Z3.3 | fill them in (field presence is unchanged; values now set) |
| #169 quadratic nesting rejection | Z3.3 | stop at the depth cap; test is a step-count bound, not timing |
| #357 temp_root non-RAII | Z3.3 | `tempfile::TempDir` in the ~12 test files |
| #601 preflight fail-open | Z3.3 | generator failure fails the existing job (no new action) |
| #168 `--var-file` not confined | Z3.6 | confine to `--root` plus config allowed roots (ADR-0027). **Pending Rand: FR-24.2 exception** |
| #1148 raise_exception | Z4.1 | already on develop (6c1d52da, tests/raise_exception.rs); add the `--strict` known-name test, then close |
| #1152 full front matter | Z4.2 | library returns all front-matter keys; CLI `--json` and wheel expose them |
| #1164 relation rules | Z4.3 | sc-composer-beads expands `options` / `each` / format-string endpoints from `<formula>.relations.json` into concrete relations |
| #1046 floors.toml | Z4.4 | read a template's declared sc-compose minimum and report it |
| #607 html_escape_mode | Z4.5 | front-matter switch plus a diagnostic for unmarked fragments; both additive |
| #1149 benchmark report pack | Z4.6 | example pack in sc-compose-packs (after Z1.6); reuse closed PR #1150 |
| #1151 sccache | Z4.7 | sccache action in existing ci.yml jobs (Rand named it 2026-12-13) |

Not in phase Z:
- **Already fixed:** #611 (wheels are abi3-py39), so close it.
- **Shipped:** #551 (bead attach/pour exist), so close it.
- **Superseded by wave 1:** #572.
- **Another repo:**
  - #361 sc-lint;
  - #503 ATM.
- **Release process, for the next publish:**
  - #648;
  - #505;
  - #502;
  - #469.
- **CI:**
  - #851;
  - #353.
- **Blocked:** #1146 (beads-cache unpublished).
- **Its own phase:** #56.
