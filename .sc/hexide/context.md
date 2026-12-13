# sc-compose: Hexide repository context

Read by hexide-bd reviewers, architects and planners before any code. This file
is a router: it states the long-term strategy in one place and points to the
records that hold the detail. If this file and a record disagree, the record
wins, and the disagreement is a finding.

## What this repository is

A standalone template-composition toolchain (Rust workspace). It must stay
independent of ATM: no `agent-team-mail-*` dependencies, no `ATM_HOME`, no ATM
path or runtime assumptions (`CLAUDE.md`, Boundary Rules).

## Layers: libraries own behavior, adapters stay thin

| Layer | Crates | Owns |
|---|---|---|
| Core library | `sc-composer` | Composition, rendering, validation, extraction semantics. "The library is the semantic source of truth" (`docs/requirements.md` §3). |
| Domain library | `sc-composer-beads` | Beads formula composition, graph and process policy (ADR-0021, ADR-0024). |
| Config adapter | `sc-compose-config` | Allowed-roots configuration (ADR-0027). |
| Pure computation | `sc-sha` | Hashing (ADR-0018). |
| Adapters | `sc-compose` (CLI), `bindings/python`, `bindings/sc-composer-beads-python`, `bindings/sc-sha-python`, `bindings/sc-sha-go` | Argument/FFI mapping and output formatting only. |

Strategy (owner, 2026-12-13): the CLI is a thin wrapper, and the Python wheel
can do everything the CLI does, plus more. Any logic that lives only in the CLI
is a layering defect: it is unreachable from the wheel. Moving it down into the
owning library is a quality fix, not a net-zero move. Sources:
`docs/requirements.md` §3; ADR-0007 (verify library/CLI boundary); ADR-0009
(Python binding parity); ADR-0015 ("bindings/python remains a thin adapter");
ADR-0024 ("CLI/Python are thin").

Dependency direction and allowed dependencies: `CLAUDE.md` Boundary Rules 1–14.

## Controlled public API

Unrequested additions or changes are declined only on these surfaces:

1. The `sc-compose` CLI: commands, flags, exit codes, `--json` fields, and
   diagnostic codes (`docs/error-code-registry.md`).
2. The Python wheels: `sc_compose` (`bindings/python`),
   `sc_composer_beads` (`bindings/sc-composer-beads-python`), `sc_sha`.
3. The Go module `bindings/sc-sha-go`.
4. The Rust library items that consumers use (listed below), and anything
   documented as public in the published crates.

A `pub` item that only other crates in this workspace use is internal
structure, not API growth. Judge it on duplication, layering and line count.

Not contract: human-readable message wording and ordering that no record
specifies. Contract: diagnostic codes, exit status, `--json` field names,
types and presence, and behavior a requirement, ADR or the registry states.
Prove behavior with tests of the spec, not with parity against old output.

## Consumers

Search these before calling anything dead.

| Consumer | Checkout | Uses |
|---|---|---|
| atm-core | `~/github/atm-core` | Crate `atm-template-sc-compose` depends on `sc-composer` 1.9.0: `compose`, `compose_with_observer_and_expanded`, `ComposeRequest`, `ComposeMode::File`, `ConfiningRoot`, `ResolverPolicy`, `IncludeDepth`, `VariableName`, `ValidationError`. It also runs the `sc-compose` CLI as a subprocess. |
| atm-bd | `~/github/atm-bd` | Python package `atm-bd-types` requires `sc-compose>=1.5.0` and calls `sc_compose.parse_template_document` and `sc_compose.ScConfigError`. |

This list was derived by searching those checkouts on 2026-12-13. Refresh it
when a consumer changes. Whatever a consumer uses is controlled API.

## Records (the detail lives here)

- Requirements: `docs/requirements.md`
- Architecture: `docs/architecture.md`
- Decisions: `docs/adrs/` (index: `docs/adrs/README.md`)
- Diagnostic codes: `docs/error-code-registry.md`
- Plan and phase records: `docs/project-plan.md`, `docs/plans/phase-<x>/`
- Engineering rules: `.claude/skills/rust-development/guidelines.txt`,
  `docs/cross-platform-guidelines.md`

## Still to route here

Planned, not yet written: a crate-responsibilities record (which library owns
each CLI feature), a CLI-to-wheel feature matrix with parity tests, and a
complete list of consumed Rust items. Until they exist, reviewers report
layering and parity gaps as findings rather than assuming an answer.
