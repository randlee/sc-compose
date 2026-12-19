# ADR-0028: Error Tables, Shared Macros and Pattern Consolidation

## Status

Superseded by ADR-0029 (2026-12-18). Was Proposed (2026-12-14, arch-comp);
D4 (test support as included files) remains in force; ADR-0029 D5 restates
the contract. Implementation:
phase Z wave 5 (`docs/plans/phase-z/wave-5.md`).

## Approval provenance

| Decision | Words (Rand, 2026-12-14) |
|---|---|
| Error text lives in constants | "I expected error consolidation to remove code. With move to const error/messages (which are excluded). I see no justification for adding code for errors" |
| Messages, not only codes | "This is NOT what I agreed to: message and hint text stayed in code instead of moving to constants" |
| Constants are the source of truth and excluded from counts | "hexide architecture encourages source of truth for const (and are outside line counts)"; "there is an sc-lint attribute to exclude lines for constants" |
| Reduction comes from consolidating patterns | "Code reduction comes from smart consolidation of patterns" |
| Macros for repeated item shapes | "It seems like using macros for many of the patterns described" |
| Tests | "We shouldn't remove test code unless it is redundant or a liability." |
| Baseline | "make v1.9.0 the line." |

## Context

Phase Z rewrote about 16,000 production lines to save about 1,100 (sc-lint
0.8.9, develop vs `e753ab9e`). Error handling was written per variant: a
message `format!`, a hint list, a code arm, a class arm, an exit arm and a
Python exception arm for each error. The CLI command flow and the wheel
`#[pyfunction]` flow were written out once per command. Test scaffolding was
copied into each file. The prototypes on `proto/errtable-composer` (`57aff52c`)
and `proto/errtable-beads` (`2503b54e`) show that tables and shared shapes
remove this code with no contract change.

## Decision

### D1. Error data is constant data

1. Every error code's wire spelling and class sit in one table per library:
   `sc-composer/src/diagnostics/code_table.rs` (`DiagnosticCode`) and
   `sc-composer-beads/src/error/codes.rs` (`BEADS_*`).
2. Message templates and recovery-hint text sit in data-only `messages.rs`
   files, one per crate. Templates use positional placeholders `{0}`, `{1}`.
3. These files hold only `const`/`static` items and docs: no `fn`, `impl`,
   `match`, `if`, `let` or loops. Each is listed in `sc-lint.toml`
   `[line_counts.exclusions]` as `"path" = "data-only constants: <what>"`. If
   logic is ever added to one, its exclusion is removed in the same commit.
4. Existing `pub const` names and values are kept (v1.9.0 line).

### D2. One lookup replaces per-variant arms

1. `sc_composer::fill(template: &'static str, args: &[&dyn Display]) -> String`
   is the only formatting function. Each crate calls it through the exported
   `sc_composer::msg!` macro. The per-crate `msg!` copies in the prototype
   become one.
2. `DiagnosticCode::class()` returns `ErrorClass`. The CLI maps class to exit
   status in `exit_codes.rs` (`CLASS_EXIT`). The wheel maps class to exception
   type in `exception_table.rs`. sc-composer holds neither.
3. Family wins over code: `ComposeError::class()` keeps v1.9.0's family
   classification for the four codes raised by more than one family
   (`ERR_CONFIG_READ`, `ERR_CONFIG_PARSE`, `ERR_VAL_OBJECT_SHAPE`,
   `ERR_RENDER_WRITE`).
4. Left inline on purpose: bd command lines and SQL (byte-exact), `{:?}`
   format specs, literal braces, path/token builders, invariant
   `expect`/`debug_assert` text, and the per-variant field mapping in
   sc-composer-beads `Display` (a table cannot read variant fields).

### D3. Where macros live

A macro is used when the repeated thing is item structure or attributes. A
function is used when it is computation.

| Macro | Home | Users |
|---|---|---|
| `msg!`, `wire_enum!` | `sc-composer`, `#[macro_export]` | sc-composer, sc-composer-beads, reports, packs, CLI, wheel |
| `py_getters!`, `py_fn!` | `bindings/python/src/wire.rs` | the wheel |
| `command!` / `emit` | `crates/sc-compose` | the CLI |

`sc-compose-config` cannot depend on `sc-composer` (boundary rule 14) and keeps
its own code. No PyO3 support crate is created. Sharing between the two
wheels would change boundary rule 13 and is deferred.

### D4. Test support is included files, not a crate

Shared test helpers are plain files under `crates/test-support/`, included
with `#[path]` from `#[cfg(test)]` modules and integration tests (the existing
precedent in `crates/sc-compose/tests/support/mod.rs:16,83`). No dev-dependency
crate is created. Tests are removed only when redundant (the covering test is
named) or a liability (flaky, wording-pinned, layout-dependent). Contract and
fixed-defect pins stay. There is no test-line budget.

### D5. Contract

Unchanged versus v1.9.0: codes, exit status, `--json` field names, types and
presence, Python exception types, rendered output and the bd command line
byte-exact. Message wording stays identical; each crate carries one table test
replaying every template against its former output.

## Consequences

- Error work lowers real production code in every crate (prototype:
  sc-composer −177, sc-compose −62, packs −28, sc-composer-beads −25,
  reports −9, wheel −84) and moves about 1,000 lines of text into excluded
  data files.
- Every count is reported twice: with and without the exclusions.
- Public removals of v1.9.0 items listed in wave 5 need Rand's approval and a
  CHANGELOG line each.
