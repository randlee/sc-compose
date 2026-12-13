# Phase y design: shared allowed-roots configuration

Records: ADR-0027 (D1–D7) and FR-4 (`docs/requirements.md:460`). Rust floor 1.98.1 (PR #1168) lands first. Author: arch-comp (hexide-bd-architect), 2026-12-12. Base: `plan/config-allowed-roots` at `2b951d37`.

## 1. Boundary map (what changes where)

| Module | Contract change | Edge |
|---|---|---|
| `sc-compose-config` (new, leaf) | New crate: `load`, `Environment`, `Settings`, `EffectiveRoots`, `AllowedRoot`, `Skipped`; owns the template-store, data-dir and log-root defaults | depends on `sc-config` (toml), `serde`, `serde_json`, `thiserror` only |
| `sc-composer` | one additive const, `DiagnosticCode::ALL: &[DiagnosticCode]` (Y3), with a unit test using an exhaustive match so a new variant missing from `ALL` fails the test | — |
| `sc-composer-beads` | `BeadComposeRequest.allowed_roots: Vec<PathBuf>` (`#[serde(default)]`); template reads are checked against working_directory **or** an allowed root; roots go into `ComposePolicy.allowed_roots` | none new |
| `sc-compose` (CLI) | Every confined command uses config roots; `bead` fills `allowed_roots` and the `bd_executable` default; store, data and log defaults come from `sc-compose-config` | → config, beads |
| `bindings/python` (`sc-compose` wheel) | Request and `expand_includes` policies gain the config roots; config warnings go through `warnings.warn` | → config |
| `bindings/sc-composer-beads-python` | The request constructor fills `allowed_roots` and the `bd_executable` default; warnings go through `warnings.warn` | → config, beads |

The only public Rust addition to `sc-composer` is `DiagnosticCode::ALL`. The enum has no other way to list its variants, and the Python `ErrorCode` fix (Y3) needs one. A list kept in the binding would be a second hand-copied list, which is the defect being fixed. The public additions are:
- the new crate's API;
- the beads request field (ADR D1);
- the missing error-code constants in the Python `ErrorCode` class (§6, Y3). These fix a defect.

## 2. `sc-compose-config` public API

```rust
// crates/sc-compose-config/src/lib.rs
pub struct Environment {
    pub home: Option<PathBuf>,                 // std::env::home_dir() in production
    pub vars: Vec<(OsString, OsString)>,       // std::env::vars_os() in production
    pub exe_dir: Option<PathBuf>,              // current_exe().parent()
    pub current_dir: PathBuf,
}
impl Environment { pub fn from_process() -> Self; }

pub struct Settings {
    pub roots: EffectiveRoots,
    pub templates_dir: PathBuf,                // SC_COMPOSE_TEMPLATE_DIR > file > platform default
    pub data_dir: PathBuf,                     // SC_COMPOSE_DATA_DIR > file > <exe>/../share/sc-compose
    pub log_root: PathBuf,                     // SC_LOG_ROOT > file > <current_dir>/.sc-compose
    pub bd_executable: Option<PathBuf>,        // file value only; the request field still wins
    pub warnings: Vec<String>,                 // each names the file/variable and the key
}
pub struct EffectiveRoots { pub roots: Vec<AllowedRoot>, pub skipped: Vec<Skipped> }
pub struct AllowedRoot { pub name: String, pub path: PathBuf, pub source: String }
pub struct Skipped { pub name: String, pub source: String, pub reason: String }

impl EffectiveRoots {
    pub fn paths(&self) -> Vec<PathBuf>;
    /// Text appended to ERR_RESOLVE_ESCAPE / ERR_INCLUDE_ESCAPE by every adapter.
    pub fn describe(&self) -> String;
}

/// Never fails (ADR D4): every problem becomes a warning or a Skipped entry.
pub fn load(start: &Path, env: &Environment) -> Settings;
```

ADR D1 names a single call, `load_allowed_roots`. It becomes `load`, because D5 added the overrides to the same layers. It is still one call. `Environment` is the only seam, so tests inject home, environment variables and folders, and never read the real `~`.

### Module layout (one owner per file, all in Y1)

| File | Content | Est. prod lines |
|---|---|---|
| `lib.rs` | the types above, `load`, `describe`, `paths` | 70 |
| `layers.rs` | builds `sc_config::Layers` (see §3); the `Lenient` source wrapper; drop-in enumeration | 75 |
| `paths.rs` | `~` expansion, base folder per source, canonicalize, project discovery | 45 |
| `defaults.rs` | **moved** from CLI `template_store.rs:363-383, 526-556` and `observability/logger.rs:45-78` (store dirs, platform user-data dir, log root) | 45 (moved) |
| **Total** | | **≈235** (≈190 new + ≈45 moved) |

## 3. Layer construction

The crate uses `sc_config::Layers` pushed in ADR D2 order. It does not use `StandardLayers`, because its slots fail the whole resolve on the first bad file, and D4 forbids that:

1. **defaults:** a `ValueSource` (`Source::default("sc-compose")`) holding `allowed_roots.sc-compose-templates = <templates_dir>` and `allowed_roots.sc-compose-examples = <data_dir>/examples`.
   - Both dirs are computed with the file-level `templates_dir` and `data_dir` overrides, which means two passes: resolve the overrides first, then the roots.
2. **drop-ins:** one `Lenient(FileSource::new(p).optional())` per `~/.sc/sc-compose.d/*.toml`, sorted by file name bytes. Other extensions are ignored.
3. **user:** `~/.sc/sc-compose.toml`, then `~/.sc/sc-compose.local.toml`.
4. **project:** `<project>/.sc/sc-compose.toml`.
5. **local:** `<project>/.sc/sc-compose.local.toml`.
6. **environment:** `Lenient(EnvSource::new("SC_COMPOSE__", env.vars))`. Values are JSON, so `false` disables an entry.

`Lenient<S: LayerSource>` delegates to `S`. On `Err(Read | Parse | Override | NonUnicode)` it records a warning in a shared `Rc<RefCell<Vec<String>>>` and returns `Ok(None)`, so that one layer is skipped.

Unknown keys: `accepts` is not used, because it errors. After `resolve()`, any top-level key outside `{allowed_roots, templates_dir, data_dir, log_root, bd_executable}`, and any `allowed_roots` value that is neither a string nor `false`, is warned about using its `ResolvedRow.source`, and then ignored.

**Project folder.** Start from `canonicalize(start)` and walk up to the nearest ancestor holding a `.sc/` folder. The home folder is excluded; its `.sc` is the user layer, so it is never also read as the project layer. If there is no `.sc` folder, the project and local layers are skipped.

## 4. Path resolution

The `ResolvedRow.source` of each value picks its base folder:

| Source | Base |
|---|---|
| `<p>/.sc/*.toml` | `<p>`, the parent of the `.sc` folder |
| drop-in, or user file under `~/.sc` | home |
| environment variable | none: must be absolute or `~`; a relative value is skipped with a warning |
| default | already absolute |

ADR D3 gives no base for environment variables, and a relative path there is unusual, so it is refused rather than guessed (one rule fewer).

- `~` and `~/…` (and `~\…` on Windows) expand to `env.home`. If home is unknown, the entry is skipped with a warning.
- A path that is not absolute is joined to its base. `std::fs::canonicalize` then resolves symlinks. On Windows this yields `\\?\` verbatim paths, which is the same form `ConfiningRoot::new` produces, so containment comparisons stay consistent. `describe()` prints the `dunce`-free display form as is.
- A path that does not exist, or that is not a folder, becomes `Skipped{reason}`. It is not an error.
- The D5 path keys resolve the same way. An unusable value produces a warning, and the next default applies.
- `bd_executable` is the exception: a bare name (no separator) stays bare, so PATH lookup still applies; only values containing a separator resolve as paths.

## 5. Wiring per deliverable

**CLI (Y4)**

- `main.rs` loads `Settings` once, after argument parsing (start = `--root`; for `bead`, the request's `working_directory`, as the beads wheel does in Y6), and before `build_logger`. The logger uses `settings.log_root`. Each warning is then logged at `warn` level to stderr or the log, never to stdout or the JSON payload, so output is unchanged (D4).
- One helper, `fn confined_policy(policy: ComposePolicy, roots: &EffectiveRoots) -> ComposePolicy`, appends `roots.paths()`. It is used at every construction site found:
  - `render_request/vars.rs:14 compose_policy`, which covers render, validate and verify;
  - the named-request paths for examples and templates;
  - `reporting/init.rs:115`;
  - `template_lint.rs` / scan.
- `frontmatter-init` takes no root, so it is unaffected.
- `bead`: after `request_from_args` (`bead.rs:36`), set `request.allowed_roots = roots.paths()`. If `request.bd_executable` is `None`, set it to `settings.bd_executable`. The hard-coded `"bd"` at `bead.rs:534` and `:609` uses the same resolved value.
- Escape decoration: `command_error.rs:186 compose_error_diagnostics` appends `roots.describe()` to the message for `ERR_RESOLVE_ESCAPE` and `ERR_INCLUDE_ESCAPE`. The settings reach it through the command context that already carries the observer.
- **Delete:**
  - `template_store.rs` `data_dir` / `user_templates_dir` / `platform_user_data_dir` / `environment_path` / `absolute_path`, with `TemplateStore::examples()` and `templates()` taking the dir from `Settings`;
  - `logger.rs` `default_log_root*`;
  - the `DATA_DIR_ENV` / `TEMPLATE_DIR_ENV` constants and their threading in `templates.rs` and `examples.rs`. Error messages name the effective dir and its source instead.
- `sc-lint.toml` `production_canonical_literals` for `SC_COMPOSE_DATA_DIR` and `SC_COMPOSE_TEMPLATE_DIR` moves to `crates/sc-compose-config/src/defaults.rs`. This is in Y1, because Y1 adds the literals.

**sc-compose wheel (Y5)**

- One function, `effective_policy(root: &ConfiningRoot, policy: ComposePolicy) -> ComposePolicy`, in `convert/paths.rs`. It runs `load(root.path(), &Environment::from_process())`, emits each warning with `warnings.warn(msg, UserWarning)`, and appends the paths to the caller's own `allowed_roots`.
- It is called from `PyComposeRequest::new` (`request.rs:56-72`) and `expand_includes` (`functions.rs:188-195`). Those two sites cover all seven confined entry points.
- `errors.rs` `resolve_error_to_pyerr` / `include_error_to_pyerr` append `describe()`. The roots are carried on the request, so the message is built where the error is raised.
- **Fold:** the four `ConfiningRoot::new` + `ERR_CONFIG_PARSE` copies into one `confining_root()` helper, and the two policy-or-default copies into `effective_policy`.

**sc-composer-beads library (Y2)**

- Add `#[serde(default)] pub allowed_roots: Vec<PathBuf>` to `contract.rs:123`.
- `render.rs:168` sets `ComposePolicy { allowed_roots: request.allowed_roots.clone(), ..Default::default() }`.
- `execute.rs:495`: a template is accepted inside `working_directory` or inside any canonicalized allowed root. Outputs stay confined to `working_directory` (ADR D6, ADR-0021).
- `bd_executable` resolution (`execute.rs:444`) is unchanged; callers fill the default.
- One helper, `fn within_any(path, roots) -> bool`, replaces the repeated inline containment checks in `validate_request` (`execute.rs:468-540`).
- The library does not depend on the config crate.

**sc-composer-beads wheel (Y6)**

- `PyBeadComposeRequest::new` (`lib.rs:521-592`) gains an `allowed_roots=None` keyword (added to the caller's list).
- It calls `load(working_directory, …)`, extends `inner.allowed_roots`, sets `inner.bd_executable` when it is `None`, and emits warnings with `warnings.warn`. Update `_native.pyi`.
- A `TemplateOutsideWorkingDirectory` error message appends `describe()`.
- **Fold:** the five wrapper `#[allow]` blocks (`lib.rs:727-830`) into one shared operation helper.

## 6. Line budget and where the removals come from

Limits (ADR-0027 phase constraint): every crate at or below its current production size; workspace at or below 35293. The new crate has no per-crate limit, but it counts toward the workspace total.

| Module | Adds | Removes | Net | Limit check |
|---|---|---|---|---|
| sc-compose-config | +235 | 0 | **+235** | new |
| sc-compose (CLI) | +45 (settings load, `confined_policy`, bead fill, describe) | −50 (store and data dir, env and home) −18 (log root) −10 (env constant threading) −12 (`"bd"` hardcodes and home probing in bead.rs) −15 (four `ConfiningRoot` wrap copies into one) | **−60** | ≤ 11977 ✔ |
| sc-composer-beads | +12 (field and policy) | −20 (`within_any` replaces the inline checks) | **−8** | ≤ 6688 ✔ |
| python (`bindings/python`) | +30 (`effective_policy`, warnings, describe) | −10 (`confining_root`) −4 (policy default) **−120 (Y3: hand-copied `ErrorCode` constants in `enums.rs:98-238` replaced by a loop over `sc_composer::DiagnosticCode`)** | **−104** | ≤ 2778 ✔ |
| sc-composer-beads-python | +25 | −30 (wrapper allows and duplication) | **−5** | ≤ 866 ✔ |
| **Workspace** | | | **+58** | ✘ needs ≥ 58 more |

The gap is closed in Y4/Y5 with no scope beyond these files:

- **Y3 also has a defect behind it.** The hand-copied constants have already drifted: `ERR_RESOLVE_ESCAPE` is missing from the Python class. The fix is required on its own merits, so this is not a cut made only to meet the budget. It deletes about 120 lines.
- **Y4 has a second removal source.** `TemplateStore` (`template_store.rs`, 501 production lines) gets `templates_dir` and `data_dir` as data, and its env lookup and path normalisation go. Expected −40 to −60 beyond the table.
- **The remaining gap:** the wave 1 aggressive review runs on the integration head, and its removal findings are triaged against the workspace cap. **The phase does not land above 35293.** If the gap remains after the wave 1 fixes, the architect files a fix bead against the largest touched file before LAND. That file is `commands/bead.rs` at 804 lines: its direct-pour struct literal is duplicated with the Python one, and a `BeadComposeRequest::new` cuts about 15 lines from each.
- **Not allowed as removals:**
  - moving `render_request/tests.rs` out of production counting, which is metric gaming;
  - module-level `#[allow]` used only to shave lines;
  - dropping public Python functions such as `compose_file`.

## 7. Tests (deterministic; no real home, environment or process timing)

| Bead | Behaviour | Test |
|---|---|---|
| Y1 | layer order and override by name; `false` disables; drop-ins sorted; home `.sc` is not the project; project discovery walks up | unit tests with a `tempfile` tree and an injected `Environment` |
| Y1 | relative path resolves against the declaring `.sc` parent; `~`; symlink canonicalized; missing or non-folder path → `Skipped`; relative env-var path → Skipped with warning | same; the symlink test is `cfg(unix)`, with a `cfg(windows)` junction-free variant using a nested dir |
| Y1 | an unparseable file, an unknown key or a bad env var each warn and skip only that layer or key; `load` never panics or errors | same |
| Y1 | D5 precedence: env var > file > default for each of the four keys; an unusable value warns | same |
| Y2 | old request JSON without `allowed_roots` still parses; a template under an allowed root renders; output outside `working_directory` is still refused | `tests/contract.rs` additions with the existing fake runner |
| Y4 | project file adds `../peer` → `render` of a template there succeeds; without it → `ERR_RESOLVE_ESCAPE` whose message lists roots and sources | CLI integration test; spawned process with `HOME`/`USERPROFILE`/`APPDATA`/`XDG_DATA_HOME` set to temp dirs |
| Y4 | a deleted root plus an unrelated render → same stdout and exit code; warning on stderr only | same |
| Y4 | the `bead` request gets the roots and the configured `bd_executable`; an explicit request value wins | `tests/bead.rs` with the fake bd script |
| Y5 | configured root honoured by `compose`, `validate` and `expand_includes`; `warnings.warn` emitted; escape message lists roots | pytest with `tmp_path` and `monkeypatch.setenv("HOME", …)` |
| Y5 | `ErrorCode.ERR_RESOLVE_ESCAPE` exists, and every `DiagnosticCode` is exposed | pytest; Y3 adds this test |
| Y6 | the beads wheel request gains the configured roots and bd default; explicit wins | pytest with `tmp_path` and `monkeypatch` |

## 8. Docs

- **Y4:** `docs/install.md` and `docs/getting-started.md` get a "Configuration" section: files, layers, an example `[allowed_roots]`, the drop-in contract for tool installers, and the D5 keys. `docs/examples.md` and `docs/architecture.md` update their store-dir references.
- **Y1:** `docs/architecture.md` crate list; CLAUDE.md boundary rule 14 and the amendments to rules 2, 3 and 13; `boundaries/sc-compose-config/config-adapter.toml`; the `sc-compose-py` and `sc-composer-beads-python` boundary `allowed_dependencies`.
- The ADR and FR-4 are already written, so no record changes.

## 9. Bead split

| Wave | Bead | Module | Dev | Depends on | Parallel with |
|---|---|---|---|---|---|
| 1 | Y1 contract: the `sc-compose-config` crate, boundary files, CLAUDE.md rules, `sc-lint.toml` literals, workspace member, Cargo deps | config | comp | PR #1168 (Rust 1.98.1) merged | Y2, Y3 |
| 1 | Y2 beads request `allowed_roots`, template-read check, `within_any` | beads | compl | — | Y1, Y3 |
| 1 | Y3 Python `ErrorCode` from `DiagnosticCode` (defect: drifted constants) | python | comps | — | Y1, Y2 |
| 2 | Y4 CLI wiring, deletions and docs | cli | comp | Y1 (`load`, `Settings`), Y2 (`allowed_roots` field) | Y5, Y6 |
| 2 | Y5 sc-compose wheel wiring | python | comps | Y1, Y3 (same crate) | Y4, Y6 |
| 2 | Y6 beads wheel wiring | beads-python | compl | Y1, Y2 | Y4, Y5 |

Wave 1 is a contract plus two independent leaves. Wave 2 is three parallel integration beads, each on a different crate, with no shared files. The critical path is Y1 → Y4.

Wave-end review runs **aggressive** (team-lead). Triage applies the phase-x lessons:
- every accepted removal is measured against its estimate before closing;
- the requested behaviour and the record-mandated API are never cut for line count.

Commands for every bead: `CARGO_BUILD_JOBS=6 just lint` and `just test`. Python beads also run `maturin build` + `pytest` for their package. Y1 and Y4 also run `cargo xwin test --no-run` (msvc), because both have Windows path code.

## 10. Out of scope (ADR D6)

- Keys other than `allowed_roots` and the four D5 keys; render policy from files.
- CLI flags, a `config` subcommand, a Python effective-roots query, a system layer, and changes to sc-config.
- Write confinement; `sc-sha` and its adapters.
- Drop-in writers in atm-bd and hexide-bd (atm repository).


## 11. Workspace `toml` 0.9 (in Y4; ruling 2026-12-13)

`sc-config` pulls in `toml` 0.9. With the workspace on 0.8, clippy `multiple_crate_versions` fails on `toml`, `serde_spanned` and `toml_datetime`. Y4 (comp, who owns the root Cargo files) moves the workspace dependency to `toml = "0.9"`.

The workspace only parses TOML (`toml::from_str`, `toml::Value`, `toml::map::Map` in `sc-composer` extract, beads render, and CLI reporting). It never serializes TOML, so rendered output cannot change.

Conditions:
- no test expectation or golden changes;
- no `allowed-duplicate-crates` and no lint suppression;
- any compile fixes stay in the call sites listed above.

If a test expectation would have to change, stop and escalate; do not regenerate.

-- arch-comp@sc-compose