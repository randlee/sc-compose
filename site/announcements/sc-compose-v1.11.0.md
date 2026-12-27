# sc-compose v1.11.0 — Your Last Line Back, and Error Codes the Compiler Checks

**Released:** December 26, 2026 · **Previous announcement:** `v1.10.1` · **Install:** [release binaries](https://github.com/randlee/sc-compose/releases/tag/v1.11.0) (preferred pinned install), `pip install --upgrade sc-compose` (Python ≥3.9, PyPI at 1.11.0), `cargo install sc-compose` (crates.io at 1.11.0), `brew install randlee/tap/sc-compose`, `winget install randlee.sc-compose`, `scoop install sc-compose`

[Changelog](https://github.com/randlee/sc-compose/blob/main/CHANGELOG.md) · [Release notes](https://github.com/randlee/sc-compose/releases/tag/v1.11.0) · [Upgrade notes](#upgrading-to-v1110)

> Two threads run through 1.11.0, and they will hit you at different layers. In the rendered
> output, the final newline of a template is back: a template that ends with a line break now
> produces a file that ends with exactly one of the same kind, where 1.10 stripped it. In the
> Rust API, `sc-error` 0.2 replaces hand-written error declarations with generated ones —
> `error_codes!` emits a typed enum per code, so a wrong parameter, a missing constructor or a
> name clash is a compile error instead of a runtime surprise. `cargo install sc-compose` finally
> carries 1.11.0; the CLI crate that lagged at 1.9.0 through the 1.10 line is published.

---

## Task-Template Author

**As a task-template author, I want rendered output to end exactly the way my template ends, so that the file I generate is byte-identical to the file git and my reviewers expect.**

The final-newline change (#1144) is the one behavioural difference in this release, and it is on
your surface. When the template text — with its includes expanded — ends with a line break, the
output file and the composed text now end with exactly one of the same kind, LF or CRLF. 1.10
removed it. If you commit rendered templates, hash them, or compare them byte for byte in a
fixture, expect a one-line difference on the next render; `verify` still accepts files rendered by
an earlier release, so a stale artifact does not turn into a verification failure, only into a
diff when you re-render.

The three render variants keep their old behaviour deliberately: `render_template`,
`render_loaded_template` and `render_all` — and output carrying a guidance or prompt block, and
Beads formulas — are unchanged. Only the composed-output path gained the trailing line.

Two new warnings were added for markup and CDATA mistakes that used to pass silently, and neither
changes output or exit status. `render` reports `WARN_RENDER_ESCAPED_MARKUP` when automatic
escaping changes a value that contains markup — add `| safe` for trusted markup, or `| e` to keep
the escaping and silence the warning. `lint` and `validate --lint` report a value that is escaped
inside a CDATA section, with the simplest fix named per case: `WARN_LINT_CDATA_UNNEEDED` and
`WARN_LINT_CDATA_ESCAPED_VALUE`.

Two diagnostics got better in the way you actually read them. A frontmatter parse error now
carries `line` and `column` in its details (#240), so the position is machine-readable instead of
only prose. A template that a Jinja `{% include %}` cannot find now gets a hint to use the
`@<path>` form (#1228) rather than a bare not-found.

## Library Consumer (Rust)

**As a Rust library consumer, I want my error declarations checked at compile time, so that the vocabulary my crate publishes cannot drift from the one sc-compose documents.**

This is the release to read the upgrade notes for. **`sc-error` 0.2** generates error declarations
instead of requiring them to be written by hand. `error_codes!` produces an enum with values per
code, and the constructor is the lower-case code name — for a Rust keyword it is a raw identifier,
so a `LOOP` code yields `r#loop`. `#[detail]` on a typed parameter of a code row puts the value in
`details` and in the generated enum while keeping it out of the message. Typed parameters
(`i32`, `i64`, `u32`, `u64`, `usize`, `f64`, `bool`, `str`, `ulid`) appear in `details`
automatically, a `wire "DEVICE.LOST"` clause renames a code's text, and `shares` lets two codes
carry one text. `#[no_alloc]` proves that conversion to `Error` cannot allocate, and `kind`
generates the matching enum without values. `error_group!` declares an enum over codes from any
crates for exhaustive matching. The generator lives in the new `sc-error-macros` crate; you depend
on `sc-error` and do not add the macros crate yourself.

The size story is real rather than aspirational: an `Error` is at most 64 bytes on 64-bit targets,
and one carrying up to two typed parameters with nothing attached never allocates.

The migration is mechanical but not optional — every library in one build must move together,
because an `Error` from 0.1 and one from 0.2 are different types. `Error::message()` now returns
`Cow<'_, str>`, so `.to_owned()` becomes `.into_owned()`. `Error::new` is no longer public: call
the generated constructor, or `Error::from_code(code, message)` when the code is known only at run
time. `ClassRow`, `CodeRow`, `Class::new` and `Code::new` are no longer public — declare rows with
`error_codes!`. `ErrorFields`, `Cause`, `Catalog`, `CatalogEntry` and `PlaceholderDoc` are
`#[non_exhaustive]`, so patterns need `..` and a `match` on `Cause` needs a `_` arm. `Code` and
`Class` compare equal on text, not on declaration, which makes a `shares` code equal to the code it
shares; `Code::same_row` tells them apart inside the crate that declares both.

Three declarations that used to compile and misbehave are now refused at build time. A class named
like a constructor in the same declaration does not compile, and the error names the clash. A code's
text must be upper-case segments starting with a letter, so a constant such as `_X` is no longer a
code. And `code` in both JSON schemas may now contain dots, so a reader that copied the old pattern
must update before it sees one — no sc-compose code has a dot.

MSRV moved in both directions, which matters when a workspace mixes crates. `sc-error`,
`sc-composer`, `sc-composer-beads`, `sc-compose-reports` and `sc-sha` now build with Rust 1.94.1,
down from 1.98.1. `sc-compose`, `sc-compose-config`, `sc-compose-packs` and the two template wheels
still need 1.98.1, because `sc-config` declares it. Release binaries, wheels and the Go native
libraries are built with Rust 1.101.0.

Also new here: **`sc-sha` set identity** — `calculate_item_hash`, `SetTotal` and `calculate_set_hash`
give an identity for a set of items that does not depend on their order and can be updated from one
changed item (#1320). It is for honest data such as cache keys, not for security. The same
operations are exposed in the Python package and the Go module, and a `ScSha` NuGet package covers
`netstandard2.1` and `net10.0` on Windows, Linux (glibc) and macOS, x64 and arm64 — the NuGet
upload follows this release separately, since its first upload is manual. `sc_error::Arg`,
`sc_error::Ulid`, `Code::same_row` and `conflicting_classes` (which reports a class name two
libraries use for different things) round out the new surface.

## Beads Alchemist

**As a beads alchemist, I want my tested formula to pour the same text it rendered, so that a value that survived review does not acquire a second layer of escaping on the way to TOML.**

Two fixes land on the formula path. TOML block-set captures, macro results and safe values are now
written once instead of being escaped again (#1290) — a template that puts such a value inside a
quoted TOML string writes it as-is, where it previously came out double-escaped. And `bead repour`
without a parent now says how to supply one: pass `--root` with the bead id, or set `parent` in the
request (#1253).

Nothing else on the Beads surface changes in this release: the `sc-error/1` documents 1.10.1
introduced, the `BEADS_*` codes, `BEADS_GRAPH_ID_INVALID` for argument-shaped direct-pour operands,
the opt-in `expand_relation_rules` sidecars and `allowed_roots` all behave as 1.10.1 documented them.
This is the release where the formula path stops quietly rewriting your output, not one that adds
new pour features.

## Python Developer

**As a Python developer, I want the sc-sha identity operations available where my scripts already run, so that a cache key computed in Rust and one computed in Python agree.**

The `sc_compose` and `sc_composer_beads` wheels are unchanged in 1.11.0 — same `T | ScError` return
contract, same codes, same exit behaviour as 1.10.1, and `requires-python >=3.9` with the same
`cp39-abi3` coordinates. The new surface is `sc-sha`: the item, total and set hash operations
ship in the `sc-sha` Python package (`calculate_item_hash`, `SetTotal`, `calculate_set_hash`), so a
Python consumer can derive the same order-independent set identity the Rust and Go callers derive.
`sc-error` 0.2's changes are Rust-only; the wheel's `ScError` accessors (`code`, `class_name`,
`severity`, `message`, `details`, `hints`, `cause`, `to_json()`) do not move.

## AI-Agent Profile Author

**As an agent-profile author, I want my composed profile to be the file the template describes, so that a profile checked into a repo does not churn on every render.**

Your capability set is unchanged this release: one profile composed once, multi-pass templates, and
resolution across Claude, Codex, Gemini and OpenCode all work as 1.10.1 documented them. Two things
reach you sideways. The final-newline change applies to composed output, so a checked-in rendered
profile gains its trailing line break on the next render — a one-line diff, not a semantic change.
And `WARN_RENDER_ESCAPED_MARKUP` will fire for a profile that embeds markup in a value; put `| safe`
on trusted markup or `| e` to keep escaping deliberately, so the warning stays meaningful instead of
becoming background noise.

## Release & Ops Engineer

**As a release/ops engineer, I want the channel I install from to carry the version I documented, so that the install line in the announcement is not aspirational.**

The caveat at the end of the 1.10.1 announcement is closed: the crates.io `sc-compose` CLI crate is
published at **1.11.0**, so `cargo install sc-compose` gets you 1.11.0 rather than 1.9.0. PyPI
`sc-compose` is at 1.11.0, the GitHub release carries the binaries, and the Homebrew, WinGet and
Scoop formulas ship the same build. Release binaries, wheels and the Go native libraries are built
with Rust 1.101.0.

The reporting CLI surface (`reports init` / `smoke` / `finalize` / `render-spec` / `index` /
`verify` / `publish-manifest`) and the observability contract (FR-9 to FR-11) are unchanged in
1.11.0. What you inherit is the new minimum-toolchain split: the binary and the two template wheels
need Rust 1.98.1, while the libraries that a downstream crate links build at 1.94.1 — so a
publish pipeline that builds everything from source should keep 1.98.1 on the image and treat
1.94.1 as a library-side floor, not a workspace one.

---

## Upgrading to v1.11.0

- **Rendered output:** composed output keeps the template's final newline. Re-render and commit the one-line diff where rendered files are checked in, hashed or compared byte for byte. `verify` still accepts files rendered by 1.10.
- **`sc-error` 0.2 (Rust, breaking):** move every library in the build together. `Error::message()` is `Cow<'_, str>`; `Error::new` is gone in favour of the generated constructor or `Error::from_code`; drop the `as` clause and let the constructor be the lower-case code name (raw identifier for keywords); `ClassRow`/`CodeRow`/`Class::new`/`Code::new` are no longer public — declare with `error_codes!`; add `..` to patterns on the now-`#[non_exhaustive]` types and a `_` arm to `match` on `Cause`; a `shares` code now equals the code it shares, so use `Code::same_row` where identity matters.
- **JSON schema readers:** `code` may contain dots. Pattern-copying readers must accept them before they meet one.
- **Warnings:** `WARN_RENDER_ESCAPED_MARKUP` and the two CDATA lint warnings are new and do not change output or exit status. Silence them with `| safe` / `| e` (markup) or by removing the escape (CDATA).
- **Hints:** a row without a hint now yields an empty `hints` list instead of a list with one empty text. Every sc-compose code has a hint, so the CLI and wheels are unaffected.
- **Toolchain:** `sc-compose`, `sc-compose-config`, `sc-compose-packs` and the template wheels need Rust 1.98.1; `sc-error`, `sc-composer`, `sc-composer-beads`, `sc-compose-reports` and `sc-sha` build at 1.94.1.

> No persona is skipped by this release. The Task-Template Author and Rust Library Consumer
> sections carry the only behaviour changes; the Python, Beads, Agent-Profile and Release sections
> gain one capability each without a migration of their own.
