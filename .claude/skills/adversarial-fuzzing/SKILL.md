---
name: adversarial-fuzzing
version: 1.3.0
description: Generate and triage adversarial templates, var-files, and rendering inputs against sc-compose by coordinating bounded background agents, differential and metamorphic checks, minimization, and regression-test promotion. Use when trying to break a rendering subsystem, validating a risky change, hunting parser/validator/rendering edge cases, or turning a confirmed fuzz failure into a unit or CLI test.
---

# Adversarial Fuzzing

Use this skill to attack one sc-compose rendering subsystem with several
focused, isolated probes. Preserve useful failures as minimal regression tests
only after reproducing and classifying them as real product bugs.

## Step 1 — Verify required CLI dependencies

Run this before selecting agents or executing a fuzz campaign:

```bash
which cargo && cargo --version
which git && git --version
```

If either command is unavailable, stop and read
`references/installation-and-troubleshooting.md` before proceeding. Do not
silently run a degraded campaign.

## Campaign contract

Require a JSON input object with these fields. Reject missing or unsafe paths
before delegating work.

```json
{
  "worktree_path": "/absolute/path/to/sc-compose-worktree",
  "target": "var-file | frontmatter | resolver | renderer | includes | cli | full",
  "baseline_ref": "optional git ref for differential checks",
  "seed": 157,
  "max_workers": 4,
  "cases_per_worker": 100,
  "per_worker_timeout_s": 120,
  "promote_regressions": true,
  "notes": "optional target-specific context"
}
```

Require `worktree_path` to be an existing absolute path inside the repository
or an explicitly approved isolated worktree. Resolve and validate all generated
paths beneath it; reject path traversal and paths outside the worktree.

Use a deterministic seed by default, cap concurrency at four workers, set a
per-worker timeout, and record the seed and campaign correlation ID in every
result. Use a fresh temporary directory for generated inputs and keep it until
the campaign is complete.

## Completion

The report is required. No campaign input, note or caller instruction can skip
it, including for a campaign with no findings. A campaign is complete only when
one PR is merged to its base branch that contains:

- the validated report package from step 10: HTML page, JSON sidecar and one
  XHTML panel per worker;
- the campaign aggregation, `site/reports/<stem>/campaign.json`, in the shape
  under First-Campaign Checklist And Evidence;
- its line in `site/reports/fuzz/index.html`;
- every regression test the campaign promoted;
- any useful new or improved cases and drivers identified under `scripts/fuzz/probes/`.

The base branch is the one that has the fuzzed code:

- code already on `develop`: the PR targets `develop` and contains the report, promoted tests, and any
  useful probe changes;
- code not on `develop` yet: the PR targets the `integrate/phase-x` branch that
  has the code. The report reaches `develop` when that branch lands.

Whoever runs the campaign, the coordinator or an agent using this skill without
it, commits all of this on a campaign branch in `worktree_path`, pushes the
branch and opens the PR. The caller merges it when it is green. Until it is
merged, do not remove the campaign's worktree or temporary directory.

### Final report

The only completion output is the final report, rendered with `sc-compose` from
`templates/fuzz-final-report.md.j2` after the PR is open:

```bash
sc-compose render --strict --root <worktree_path> \
  --file .claude/skills/adversarial-fuzzing/templates/fuzz-final-report.md.j2 \
  --var-file <campaign-dir>/final-report.json \
  --output <campaign-dir>/final-report.md
```

`final-report.json` holds the values:

```json
{
  "pr": 1234,
  "commit": "full SHA of the pushed report commit",
  "report_path": "site/reports/20260729-1-fuzz-report.html",
  "summary": {
    "workers": 4,
    "failed_workers": 0,
    "iterations": 400,
    "confirmed_bugs": 1,
    "intentional_boundaries": 0,
    "inconclusive": 0,
    "promoted_tests": 1
  },
  "findings": [
    {"id": "FUZZ-001", "status": "confirmed_bug", "summary": "one line"}
  ]
}
```

Every value is required; `findings` is `[]` when there are none. `sc-compose`
refuses the render when a value is missing. Then do the missing work; never
invent a value, leave one empty, or write the report by hand. Return the
rendered file unchanged.

### After the campaign

The caller plans fixes for the confirmed bugs, and verifies that the report
exists. Take `<pr>`, `<commit>` and `<report_path>` from the final report;
`<stem>` is the report's file name without `.html`. Every command must succeed, and the PR state must be `OPEN` or `MERGED`:

```bash
gh pr view <pr> --json state
git fetch origin pull/<pr>/head
git merge-base --is-ancestor <commit> FETCH_HEAD
git cat-file -e <commit>:<report_path>
git cat-file -e <commit>:site/reports/<stem>/campaign.json
```

If one fails, the campaign is not complete: send it back to whoever ran it.

`scripts/check_fuzz_reports.py` checks the merge. Release preflight runs it and
fails while a pushed report is not merged. Run it locally before a phase-end
freeze; there it also finds reports left uncommitted in a worktree.

Changes to this skill always go through a PR.

## Workflow

1. Verify the CLI dependencies above.
2. Inspect the target subsystem, current tests, repository boundary rules, and
   the requested baseline. Keep the user's existing changes intact. Run the
   central suite first, using already-built binaries and the campaign seed:

   ```bash
   python3 scripts/fuzz/run.py --head-cli <head-cli> --base-cli <base-cli> \
     --head-python <head-python> --seed <seed> --cases <cases-per-worker> \
     --probe all --out <campaign-dir>/suite
   ```

   Add `--roots <roots-json>` when the approved corpus inventory is available.
   Without it, corpus is explicitly not run; never present it as a pass. Exit 0 means no candidates, 1 means candidates, and 2 means bad input or
   a probe that failed. Missing roots do not change the exit of `--probe all`;
   check the corpus status in `suite.json` and report it. Use `suite.json` and the per-probe
   JSON files as the workers' starting evidence, then attack freely.
3. Use the Agent Runner to invoke the registered
   `sc-adversarial-fuzz-coordinator` agent as the primary coordinator with the
   campaign contract. Do not invoke an unregistered agent path. End the prompt
   with this instruction: "Commit the report package, promoted tests, and useful probe changes on a
   campaign branch, push it, and open a PR to `<base branch>`, the branch that
   holds the fuzzed code. Return only the rendered final report."
4. Give workers the matching suite evidence, then have the primary coordinator
   spawn focused workers in the background with `run_in_background: true`. Each worker gets a distinct fuzz
   task, runs one bounded fuzz test, and returns exactly one structured JSON
   result with its test inputs, iteration count, pass/fail counts, and any
   candidate finding.
5. Aggregate worker results in correlation-ID order. Surface partial failures;
   never discard a timeout, malformed response, or worker error.
6. Reproduce each candidate failure in the primary coordinator's worktree,
   minimize the template and input while retaining the failure, and classify
   the outcome using the oracle rules below. For every candidate that remains
   plausible, the primary may deploy background explore agents to locate the
   relevant requirement, ADR, or NFR, establish root cause, and recommend the
   next change. Merge their conclusions into the worker's structured result.
7. When a candidate is a confirmed product bug and `promote_regressions` is
   true, add the smallest durable test to the nearest existing test suite.
   Prefer inline fixtures for small cases and checked-in fixtures for complex
   templates. Do not change production code or silently implement a fix during
   a fuzz campaign.
8. Run targeted tests, then the repository's required formatting, test, lint,
   and boundary checks when a regression test was added.
9. Summarize confirmed bugs, promoted tests, unresolved candidates, and
   campaign limits for the report package.
10. After the campaign summary is complete, have the primary coordinator
    investigate every candidate failure before producing the report. It may
    deploy background explore agents to locate the relevant requirement, ADR,
    or NFR; establish the evidence-backed root cause; and identify the
    recommended change. Preserve those conclusions in the worker's structured
    JSON envelope. Then generate one report package for the fuzz session. Each
    swarm worker runs one bounded fuzz test and returns one structured result;
    the package contains one XHTML panel per worker. Use the reusable
    `.claude/skills/html-report/templates/fuzz-run-agent.xhtml.j2` template for
    those panels and delegate the single main HTML/JSON package to the
    `html-report-generator` background agent. Its top-level `summary_html` must
    be a compact table with the fuzz-run description, iteration count, pass
    fraction (`passed/iterations`), and a simple PASS/FAIL result. Keep each
    panel's `json_payload` equal to the worker's durable evidence envelope and
    provide `context_text`; do not invent a second campaign schema. Write real
    session artifacts to `site/reports/`, assigning a 1-based sequence in
    deterministic session order and resetting it for each campaign day. The
    filename stem must be `YYYYMMDD-N-fuzz-report`, for example
    `site/reports/20260729-1-fuzz-report.html`; keep the matching `.json`
    sidecar and one companion `.xhtml` panel per worker under the derived
    `site/reports/20260729-1-fuzz-report/` directory, using a deterministic
    worker suffix when more than one panel is present. The report generator
    must validate the HTML output with `html-validate` and every XHTML panel
    with `xmllint --noout` before the session is reported complete. Review-only
    examples belong under `docs/examples/fuzz-run-report/`, not
    `site/reports/`.
    List the report with one line at the top of `site/reports/fuzz/index.html`
    (link `../<stem>.html`, text `YYYYMMDD-N`, a note of at most eight words);
    never edit `site/reports/index.html` and never put hashes, paths or
    versions in the list. See `html-report/fuzz-run-agent-contract.md`,
    Report index.
11. Copy the `suite.json` object into `campaign.json` under `suite`. Add useful
    new drivers or cases to `scripts/fuzz/probes/`. Commit them with the report
    package and promoted tests, push and open the PR, then return the rendered
    final report as described under Completion.

## Release-corpus gate (O.5)

For a release-candidate campaign, the coordinator must load the pinned root
inventory supplied by the sprint. A root is usable only when both its path and
its pinned commit exist and `git -C ROOT rev-parse PINNED_COMMIT` succeeds.
Never replace an unavailable root with a local copy or report an unverified
root as clean. Record an unavailable root as a blocking campaign error with an
owner and handoff action.

For every usable root, enumerate hidden files with `rg --files --hidden
-g '!.git'`, count the supported JSON-template suffixes, and record every
path-level result. Search literal-quoted placeholders separately from bare
complete-value placeholders. Keep mode/annotation, diagnostic code, and migration owner in durable
evidence, using public-safe labels. Keep private repository names, paths and
pins only in the local inventory; never commit them in reports or probes. External repositories are read-only; fixes are separate owner
worktrees and PRs.

The release oracle has two independent assertions:

1. A successful JSON render is a PASS only after parsing the complete emitted
   body with `serde_json`. Capture the exact template, context, effective mode,
   parser result, and diagnostic code in the worker envelope. A parser error,
   success-status/body mismatch, timeout, or emitted partial body is FAIL.
2. The permanent compatibility probe must reject the quoted
   `{"value": "{{ value }}"}` shape under `auto` before emitting a body, and
   must render one safe string plus exactly one deprecation diagnostic under
   explicit `legacy`. This catches the 1.4.0 double-quote regression without
   treating intentional negative fixtures as release failures.

The release report must distinguish `clean`, `intentional_boundary`, and
`owned_actionable` findings. A root with owned findings may pass campaign
execution only when each finding has a named owner, public-safe case identifier, minimal
reproducer, expected oracle, observed result, reproduction count, and
follow-up commit/PR requirement; it cannot produce an unconditional release
recommendation. The release gate is green only when all pinned roots are
available, parser-backed campaign cases pass, and no owned actionable finding
remains. Keep the actual scanned count and public-safe root labels in the report; retain
private root paths in the local inventory only. Do not repeat an estimated
repository count as evidence.

## Worker portfolio

Ask the coordinator to deploy only the workers relevant to `target`; use all
four for `full`:

| Worker | Focus | Primary probes |
| --- | --- | --- |
| `shape-probe` | Values and ingress | recursive JSON/YAML trees, mixed arrays, empty values, numeric edge cases, object/map nesting |
| `template-probe` | Jinja behavior | nested loops, conditionals, includes, delimiters, whitespace, missing/optional fields, Unicode |
| `boundary-probe` | Negative contract | malformed files, non-object var-files, invalid YAML keys, invalid names, stable diagnostics, path confinement |
| `differential-probe` | Change/regression oracle | baseline-vs-head behavior, JSON/YAML parity, deterministic output, timeout/panic/hang detection |

Each worker must stay within its target, use bounded generation, and return a
standard fenced JSON envelope. Workers may create temporary inputs and logs,
but must not edit production code, commit changes, or delete user files.

When a finding cannot be traced to an existing requirement or ADR, record that
absence explicitly and assess whether it is a genuine contract gap. The
recommended action must be one of: create or update a requirement/ADR before
implementation when the behavior is supported and the gap is real; document
why no new requirement/ADR is needed when the behavior is intentionally
unsupported or too narrow; or leave the assessment pending with a named owner
when product intent is not yet established. Do not create documentation merely
because a finding lacks a reference.

## Oracle and triage rules

Classify a candidate as a confirmed bug only when at least one condition holds:

- the process panics, hangs, exceeds the configured timeout, or exits with an
  unexplained internal error;
- a valid input that the documented contract accepts renders incorrectly;
- equivalent JSON and YAML inputs produce different semantics without a
  documented reason;
- a metamorphic relation fails, such as adding an unused object field changing
  output or reordering independent inputs changing deterministic output;
- a formerly valid input regresses against `baseline_ref`;
- a stable diagnostic code or top-level boundary is violated.

Do not file a bug for an intentional validation error, a malformed test input,
an unsupported feature explicitly documented by the target contract, or an
oracle that cannot establish expected behavior. Preserve such cases as
negative-coverage notes when they reveal a missing contract.

For every candidate, require:

```json
{
  "id": "FUZZ-001",
  "status": "confirmed_bug | intentional_boundary | inconclusive",
  "subsystem": "var-file",
  "seed": 157,
  "command": "cargo run ...",
  "minimal_template": "...",
  "minimal_input": "...",
  "observed": "...",
  "expected_oracle": "...",
  "diagnostic": "optional code",
  "requirement_trace": "existing requirement/ADR, or explicit no-coverage statement",
  "requirement_follow_up": "create/update, no-new-doc rationale, or named decision owner",
  "reproduction_count": 3,
  "recommended_test": "..."
}
```

Minimize by deleting unrelated template blocks, variables, fields, array
members, and nesting while re-running the exact command. Keep the smallest
reproducer that fails at least three times, or record nondeterminism explicitly
if it cannot be reproduced deterministically.

## Regression-test promotion

Promote only `confirmed_bug` candidates. Place tests according to behavior:

- pure value conversion/validation: `crates/sc-composer` unit tests;
- CLI ingress, diagnostics, or output: `crates/sc-compose/tests/cli.rs` or
  `json_cli.rs`;
- cross-platform path or boundary behavior: the existing boundary test suite.

Every promoted test must include the minimized input, expected output or stable
diagnostic, and a short comment naming the fuzz finding ID. Avoid comments that
leak campaign-only assumptions; document the user-visible invariant instead.

After promotion, run:

```bash
cargo fmt --all --check
cargo test --workspace
cargo clippy --all-targets --all-features -- -D warnings
```

Also run the repository's boundary checks. A test that cannot
be made deterministic or cross-platform should remain a finding, not be
promoted as a flaky regression.

## Aggregation contract

The aggregation is the durable JSON report below. Write it to
`site/reports/<stem>/campaign.json`. It is separate from the page generator's
`<stem>.json` sidecar, which does not hold it. The final report is the only reply. Represent timeouts
as recoverable worker failures and do not retry more than once.

## First-Campaign Checklist And Evidence

Use this checklist for the first real campaign (owned by E.3) and for later
independent quality-mgr passes:

1. Confirm the requested worktree is an existing approved absolute path and
   record the baseline ref. Do not claim E.1 is merged unless the target
   integration branch actually contains it.
2. Record the seed, target, worker cap, cases per worker, timeout, promotion
   flag, campaign ID, and generated campaign directory before launching.
3. Run the full target with the four registered workers when `target` is
   `full`; record every correlation ID, worker target, case count, status,
   timeout, and error.
4. Record every candidate with the exact command, minimized input/template,
   expected oracle, observed result, diagnostic, and reproduction count.
5. Record classification and promotion decisions. A confirmed bug needs three
   reproductions and a durable owning-crate test; an unresolved confirmed bug
   needs a next owner. Do not claim the pipeline is proven in E.2.
6. Run the relevant validation gates and finish as described under Completion.

The durable report must be a JSON object matching this contract:

```json
{
  "schema_version": "adversarial-fuzzing/v1",
  "campaign": {
    "campaign_id": "e3-20260729-0001",
    "worktree_path": "/absolute/approved/worktree",
    "target": "full",
    "baseline_ref": "optional git ref",
    "seed": 157,
    "max_workers": 4,
    "cases_per_worker": 100,
    "per_worker_timeout_s": 120,
    "promote_regressions": true
  },
  "suite": {"commit": "suite revision", "seed": 157, "cases": 100, "head": {}, "base": {}, "head_python": null, "probes": {}},
  "workers": [
    {
      "correlation_id": "shape-probe",
      "target": "var-file",
      "status": "success | failed | timed_out",
      "cases_run": 100,
      "finding_ids": ["FUZZ-001"],
      "error": null
    }
  ],
  "findings": [
    {
      "finding_id": "FUZZ-001",
      "worker_correlation_id": "shape-probe",
      "classification": "confirmed_bug | intentional_boundary | inconclusive",
      "command": "cargo run ...",
      "minimal_template": "...",
      "minimal_input": "...",
      "expected_oracle": "...",
      "observed_result": "...",
      "diagnostic_code": null,
      "reproduction_count": 3
    }
  ],
  "promoted_tests": [
    {
      "finding_id": "FUZZ-001",
      "test_path": "crates/sc-compose/tests/cli.rs"
    }
  ],
  "unresolved_candidates": [
    {
      "finding_id": "FUZZ-002",
      "next_owner": "team-lead"
    }
  ],
  "summary": {
    "all_successful": true,
    "confirmed_bugs": 0,
    "intentional_boundaries": 0,
    "inconclusive": 0,
    "failed_workers": 0
  }
}
```

The `suite` object is the actual suite.json object, not a fabricated summary.
A campaign without it is incomplete. Order workers and findings deterministically by correlation ID and finding ID.
`all_successful` is false for any worker failure or timeout. A report with no
findings but incomplete execution is not a passing no-finding campaign.

## Safety and cleanup

- Never run destructive commands, network-facing services, or arbitrary code
  from generated templates.
- Do not expose secrets, environment dumps, or unrelated repository contents in
  findings.
- Keep all writes inside the approved worktree and temporary campaign directory.
- Never reset, clean, or overwrite the user's existing changes.
- Remove temporary inputs and the campaign worktree only after the report PR is
  merged.
- Commit the report package, its index line, promoted tests, and useful new
  probe cases or drivers under `scripts/fuzz/probes/`. Never commit production
  fixes, private repository names or paths, or home paths in a campaign.
