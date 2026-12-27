# Phase ad: sc-error 0.2 in sc-compose

The design of `sc-error` 0.2 moved to its repository on 2026-12-27: [design](https://github.com/randlee/sc-error/blob/develop/docs/design/0.2.0.md),
[current rules](https://github.com/randlee/sc-error/blob/develop/docs/adrs/0001-sc-error-design.md). Section numbers in the plan files of this phase refer to that document.
This file keeps only section 10, which is about sc-compose. It describes the change as planned for 1.11.0; the current
rules are in [ADR-0029](../../adrs/0029-one-error-value-per-library.md). "D2" in it is a decision in section 12 of the design.


## 10. Impact on sc-compose, and how it adapts

### 10.1 What users see

| User | Effect |
|---|---|
| CLI, JSON and exit codes | None. Same codes, documents and exit statuses |
| Python wheels | None. `message` is still a `str` |
| Templates | None |
| Rust callers of our libraries | Must move to `sc-error` 0.2. `error.message().to_owned()` becomes `.into_owned()`. Matching on `code()` still works |

### 10.2 What changes in our code

1. **Callers of `message()`.** 28 lines in 17 files, almost all `.to_owned()` to `.into_owned()`. They change in the
   same commit as the error value, because the workspace does not compile in between.
2. **Two places rely on telling a `shares` variant from its base**, and would change behaviour silently:
   - `crates/sc-composer-beads/src/graph.rs:107`, `POLICY_ERRORS`: for a request with a revision policy, an ordinary
     `BEADS_GRAPH_CONFLICT` would be returned as an error instead of recorded in a receipt.
   - `crates/sc-composer-beads/src/error_json.rs:50`, `refused`: `BEADS_OUTPUT_PATH_INVALID` would gain a
     refusal diagnostic in the receipt.

   Both use `same_row` instead, which keeps today's behaviour. We found these by reading the code; **no
   existing test failed for either**, so the work adds a test for each before the comparison rule changes. A third
   site, `graph.rs:726`, also matches a shared code, but its result is the same either way.
3. **Tests that state the old rule** (`identity.rs` and `sample_table.rs` in `sc-error`; `error_catalog.rs` in
   sc-composer-beads) are rewritten to state the new one. One CLI test (`command_error.rs:303`) builds a class row by
   hand and moves to a declared class. This is a rule change, not a weaker test.
4. **Class tables.** sc-composer and sc-compose-config both declare `NOTICE`. They become one class, and both already
   mean exit 0, so one row of `CLASS_EXIT` is removed. No other class name repeats. Their descriptions are already the same text, so
   `conflicting_classes` passes; a test asserts it over all our catalogs.
5. **Minimum Rust version.** Every crate declares the workspace value, 1.94.1; the lint rule `SCB-MANIFEST-001` requires one
   value. `sc-config` declares 1.98.1 in every release since 0.3.0, so on an older toolchain Cargo refuses the five crates
   that link it and names it as the reason: `sc-compose-config`, `sc-compose-packs`, `sc-compose` and two Python
   wheels. Their own code compiles on 1.94.1, and no library that atm-core uses is among them. An existing CI job checks
   both: all code with declared versions ignored, and the seven other crates with them enforced.
6. **Release toolchain.** The CLI, the wheels and the other binaries are built with the latest stable Rust, 1.101.0 today;
   1.98.1 is pinned now. The pin stays an exact number, so builds are repeatable, and is raised as part of preparing each release.
   Two style lints that are new in 1.101 stay off: `assert_is_empty` (188 places, nearly all tests) and
   `try_from_instead_of_from_str` (its fix would change public types). The other new findings are fixed.

### 10.3 What sc-compose does not do

- It does not convert existing rows to typed parameters. That would add keys to `details` in shipped JSON for no
  asked benefit. New rows may use them.
- It does not rename codes or add dots.
- It does not add groups to its own code. Its few `code() ==` checks each handle one case. The examples and
  tests in `sc-error` exercise groups.

### 10.4 Records amended

ADR-0029 D1 (signatures, identity, minimum Rust version), D2 (grammar) and D7 (code pattern), as one dated
amendment; ADR-0027 D7 (Rust floor); requirements section 6 (release rule, D2 below); architecture 3.10; `boundaries/sc-error/shared-library.toml`;
`docs/error-document.md`; both schemas; `sc-error`'s README and changelog.
