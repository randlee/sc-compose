# sc-compose: Hexide context

Router for the long-term architectural strategy. Records hold the detail; if
they disagree with this file, the record wins and the gap is a finding.

## Strategy

- Libraries own behavior; the CLI and bindings are thin adapters
  (`docs/requirements.md` §3; ADR-0007, ADR-0015, ADR-0024).
- The Python wheel does everything the CLI does, plus more (owner,
  2026-12-13; FR-31). Logic only the CLI can reach is a layering defect.
- Independent of ATM (`CLAUDE.md`, Boundary Rules 1–14).

## Layers

| Layer | Crates |
|---|---|
| Core library | `sc-composer` |
| Domain library | `sc-composer-beads` (ADR-0021, ADR-0024) |
| Config | `sc-compose-config` (planned, ADR-0027; phase Z) |
| Packs | `sc-compose-packs` (planned, phase Z; pending Rand) |
| Reports | `sc-compose-reports` (planned, non-production, phase Z; CLI/wheel edge pending Rand) |
| Pure computation | `sc-sha` (ADR-0018) |
| Adapters | `sc-compose` (CLI), `bindings/*` |

## Controlled public API

Only these surfaces are API: the CLI (commands, flags, exit codes, `--json`
fields, diagnostic codes in `docs/error-code-registry.md`), the Python wheels,
the Go module, and Rust items consumers use. A `pub` item that only workspace
crates use is internal structure.

Contract: codes, exit status, `--json` fields, and behavior a record states.
Message wording is not contract. Prove behavior with tests of the spec, not
parity with old output.

## Consumers

Search before calling anything dead.

| Consumer | Checkout | Uses |
|---|---|---|
| atm-core | `~/github/atm-core` | `sc-composer` 1.9.0: `compose`, `compose_with_observer_and_expanded`, `ComposeRequest`, `ComposeMode::File`, `ConfiningRoot`, `ResolverPolicy`, `IncludeDepth`, `VariableName`, `ValidationError`; the `sc-compose` CLI as a subprocess |
| atm-bd | `~/github/atm-bd` | wheel `sc-compose>=1.5.0`: `parse_template_document`, `ScConfigError` |

Derived by code search, 2026-12-13; may be incomplete.

## Records

`docs/requirements.md`, `docs/architecture.md`, `docs/adrs/`,
`docs/error-code-registry.md`, `docs/project-plan.md`,
`docs/plans/phase-<x>/`.

## To route here

Crate responsibilities per CLI feature; CLI-to-wheel feature matrix with parity
tests; complete consumed-items list.
