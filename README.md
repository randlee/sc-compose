# sc-compose

<p align="center">
  <strong>Compose once. Render deterministically. Ship everywhere.</strong>
</p>

<p align="center">
  <a href="#install"><img src="https://img.shields.io/badge/install-brew%20%7C%20scoop%20%7C%20winget%20%7C%20cargo%20%7C%20pip-4c1" alt="Install: brew | scoop | winget | cargo | pip"></a>
  <a href="https://crates.io/crates/sc-compose"><img src="https://img.shields.io/crates/v/sc-compose?label=crates.io" alt="crates.io"></a>
  <a href="https://pypi.org/project/sc-compose/"><img src="https://img.shields.io/pypi/v/sc-compose?label=PyPI" alt="PyPI"></a>
  <a href="https://github.com/randlee/sc-compose/actions"><img src="https://img.shields.io/github/actions/workflow/status/randlee/sc-compose/ci.yml?branch=develop&label=CI" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License: MIT"></a>
</p>

<p align="center"><a href="https://randlee.github.io/sc-compose/">Project website</a></p>

---

**sc-compose** is a standalone CLI and library for teams whose templates have
outgrown copy-paste. Compose templates from shared, version-controlled
fragments, declare inputs up front, and render deterministic output across any
runtime — AI agent profiles, pytest fixtures, .NET harnesses, HTML reports, and
service configs.

**One engine, everywhere.** A single Rust library (`sc-composer`) drives the
CLI (`sc-compose`), Python bindings, and any embedded host. Templates are
Jinja2 with YAML frontmatter. Shared fragments use `@`-include. Required inputs
fail loudly at render time — no guessing, no silent defaulting.

For AI agent workflows, one profile resolves across Claude Code, Codex, Gemini,
and OpenCode through each runtime's native search chain, with a shared
`.agents/` fallback so you override only the runtimes that genuinely need it.

---

## Quickstart

```bash
# Install
brew install randlee/tap/sc-compose        # macOS
winget install randlee.sc-compose           # Windows
scoop bucket add randlee https://github.com/randlee/scoop-bucket
scoop install sc-compose                    # Windows (Scoop)
cargo install sc-compose                    # from source
pip install sc-compose                      # Python

# Render your first template
echo 'Hello {{ name }}!' > hello.txt.j2
sc-compose render --file hello.txt.j2 --var name=World
# → Hello World!
```

---

## Feature Highlights

.html, .htm, .xml and .xhtml templates automatically escape markup values. Use
`| safe` for trusted markup or `| e` to explicitly keep escaping and silence
the escaped-markup warning.

| Content | Template form |
| --- | --- |
| Short values, attributes and HTML text | Plain `{{ value }}`; automatic escaping keeps it text. |
| JSON or long text in XML | CDATA with `{{ value \| cdata_escape }}`. |
| Trusted markup outside CDATA | `{{ value \| safe }}`. |

Do not use CDATA in HTML. `lint` and `validate --lint` recommend removing
unneeded CDATA markers or adding `cdata_escape` when a value inside them
would still be escaped.

### Compose Templates from Shared Fragments

Place shared conventions in one file. Reference them from everywhere. Edit
once, every downstream template picks up the change.

```
@<_includes/house-style.md>
```

Includes nest, cycles are detected, paths are confined to the workspace root.

An optional section can use a standalone file include inside a Jinja condition.
For example, `main.md.j2`:

```jinja
---
defaults:
  self_certify: ""
  self_certify.acknowledgement: ""
---
Checklist
{% if self_certify -%}
@<self-certify.md.j2>
{% endif -%}
```

The shared `self-certify.md.j2` fragment:

```jinja
Acknowledgement: {{ self_certify.acknowledgement }}
```

Supply the object in `values.json`:

```json
{"self_certify":{"acknowledgement":"Approved."}}
```

Run `sc-compose render --file main.md.j2 --strict --var-file values.json`
to render the acknowledgement, or omit `--var-file` to leave the optional
section out. The object must come from `--var-file`: `--var` passes text.
File includes expand before Jinja conditions, so the fragment must exist even
when its section is omitted. A Jinja `{% include %}` finds only templates
supplied in memory; it does not read sibling files.

### Declare Inputs Up Front

YAML frontmatter makes required inputs explicit:

```yaml
---
required_variables:
  - task_id
  - branch
defaults:
  pr_target: develop
---
```

Missing a required variable? `sc-compose` fails with an actionable diagnostic
that names the missing variable, the file that declared it, and the include
chain. Custom frontmatter data goes under `metadata:`; any other unknown
top-level key is ignored with a warning.

A template can also reject inputs itself:
`{{ raise_exception("channel must be stable or beta") }}` stops the render with
`ERR_RENDER_RAISED` (exit 2) and your message. See the `release-checklist`
example.

### One Profile Across Four Runtimes

Author an agent profile once under `.agents/agents/`. Override only the
runtimes that need specialization:

```
your-repo/
├── .agents/agents/reviewer.md    ← works for Claude, Codex, Gemini, OpenCode
├── .claude/agents/               ← Claude-only overrides (optional)
├── .codex/agents/                ← Codex-only overrides (optional)
```

`sc-compose render --mode profile --kind agent --agent reviewer --runtime claude`

### Multi-Pass Nested Templates (v1.3.0)

Progressive resolution: deploy-time → install-time → invocation-time variables
in one file. Outer passes use more braces; inner passes use fewer. Shared
fragments (`@`-include) work at every pass.

```bash
# Render all three passes
sc-compose render config.yaml.2.j2 --all \
  --pass 3 --var-file deploy.json \
  --pass 2 --var-file install.json \
  --pass 1 --var-file invoke.json

# Verify deployed config hasn't drifted
sc-compose verify deployed.yaml --against config.yaml.2.j2 --all --pass ...
```

### Bundled Examples & Personal Templates

```bash
sc-compose examples                         # discover starter templates and inputs
sc-compose examples list                    # same listing, with sample --var-file paths
sc-compose examples pytest-fixture          # generate test stubs
sc-compose templates add my-template.md.j2  # save for reuse
sc-compose templates my-template            # render by name
```

### Reporting Subsystem

Produce compliance evidence from declarative specs:

```bash
sc-compose reports init              # scaffold report catalog
sc-compose reports smoke             # render smoke report fixture
sc-compose reports render-spec spec  # render from semantic spec
sc-compose reports finalize          # materialize metadata
sc-compose reports publish-manifest  # CI handoff manifest
```

### Beads Workflows from Templates

`sc-compose bead` turns templates into [Beads](https://github.com/gastownhall/beads)
(`bd`) work. Loops, conditionals and includes run in sc-compose at render
time, so `bd` receives a flat, fully-resolved formula and only validates and
creates it.

```toml
# release.formula.toml.j2 — sc-compose values use triple braces
formula = "release"
version = 1
type = "workflow"

{% for stage in ["build", "verify", "publish"] %}
[[steps]]
id = "{{{ stage }}}"
title = "{{{ stage | capitalize }}} {{{ version }}}"
{% if not loop.first %}
needs = ["{{{ loop.previtem }}}"]
{% endif %}
{% endfor %}
```

```bash
sc-compose bead render         --request req.json  # write the formula only
sc-compose bead validate       --request req.json  # + bd cook --dry-run
sc-compose bead preview-attach --request req.json --json  # plan; writes nothing
sc-compose bead attach         --request req.json --json  # create under an existing bead
```

| Goal | Operations |
|------|------------|
| Produce the formula file | `render` |
| Check that `bd` accepts it | `validate` |
| Create a new workflow (new root bead plus steps) | `preview-pour`, then `pour` |
| Add steps under a bead that already exists | `preview-attach`, then `attach` |

- **One request, one receipt.** Each command takes a complete
  `sc-compose/beads/v1` JSON request (template, output path, variables,
  `parent`/`ref` for attach) and returns a receipt listing every bead and edge
  as `created` or `existing`.
- **Safe to re-run.** Use `repour` to apply changed plan-owned fields to an
  existing graph while preserving bead ids and runtime state. A repeat
  `attach` reports the same ids as `existing`, and a missing edge comes back as
  a ready-to-run `bd dep add` command. All beads and edges are created in one
  `bd create --graph` transaction.
- **No registry needed.** A rendered formula anywhere in the workspace is
  poured as a graph; formulas in the Beads `formulas/` registry still pour by
  name with Beads `vars`, `loop` and `gate` support.
- **Writes are opt-in.** `pour` and `attach` require
  `"pour_authorization": "CreatePersistentBeads"`; previews never write.
- **Missing inputs fail.** An unset `{{{ variable }}}` with no frontmatter
  default is refused with `BEADS_RENDER_FAILED` before anything is written.
- **Renderer choice (since 1.8.0).**
  - The default, `--render-by sc-compose`, renders both `{{ }}` and `{{{ }}}`
    once. `--render-by bd` keeps the 1.7.0 behaviour.
  - `bead pour FORMULA --var KEY=VALUE` pours a formula directly, without a
    request file.
  - `bead repour FORMULA --root <bead-id>` re-applies an updated plan onto the
    beads already poured, keeping ids and runtime state.

The same contract is available as the `sc-composer-beads` Rust crate and
Python package (`pip install sc-composer-beads`; `from sc_composer_beads import
BeadComposeRequest, attach`). Requires `bd` 1.3.1 on `PATH`. Full guide:
`sc-compose help bead` ([manual](crates/sc-compose/docs/manual/bead.md)), and a
runnable recipe in [`examples/beads/release-under-epic`](examples/beads/release-under-epic/README.md).

### Python Bindings

```python
from sc_compose import compose, render_template, Renderer

result = render_template("Hello {{ name }}", {"name": "world"})
# Multi-pass rendering:
# compose(request) — full pipeline with ComposePolicy.passes
```

`compose`, `compose_file`, and `render_loaded_template` check JSON output
using the same format detection as the CLI. Malformed JSON returns an
`ScError` with code `ERR_RENDER_JSON_MALFORMED`.

Pre-built wheels for macOS, Linux, Windows (Python 3.9+; Windows ARM64 requires 3.11+).

### Go Bindings

The generated `sc-sha-go` module exposes typed Go bindings for the canonical
`sc-sha` file and composition hash operations:

```bash
go get github.com/randlee/sc-compose/bindings/sc-sha-go@bindings/sc-sha-go/v1.5.0
```

Import the generated package from
`github.com/randlee/sc-compose/bindings/sc-sha-go/go/sc_sha_go`. See
[`docs/integrations/sc-sha-go.md`](docs/integrations/sc-sha-go.md) for the
native target matrix, release layout, conformance vectors, and consumer
handoff requirements.

---

## Install Matrix

| Platform | Method | Command |
|----------|--------|---------|
| macOS | Homebrew | `brew install randlee/tap/sc-compose` |
| Windows | Winget | `winget install randlee.sc-compose` |
| Windows | Scoop | `scoop bucket add randlee https://github.com/randlee/scoop-bucket`<br>`scoop install sc-compose` |
| Any (Rust) | crates.io | `cargo install sc-compose` |
| Any (Python) | PyPI | `pip install sc-compose` |
| Any (Python) | PyPI | `pip install sc-composer-beads` (Beads composition) |
| Any (source) | cargo | `cargo build --release -p sc-compose` |
| Rust lib | Cargo.toml | `sc-composer = "1.9.0"` |
| Rust lib (Beads) | Cargo.toml | `sc-composer-beads = "1.9.0"` |

For a pinned version in CI or production, install the GitHub Release binary
and verify its checksum. Cargo installs build from source and depend on the
availability of the selected dependencies and a compatible toolchain. The
workspace crates are released together and are not designed to be mixed across
versions. See
[docs/install.md](docs/install.md).

Homebrew, Scoop, and GitHub Release archives include the bundled examples.
Winget's portable ZIP installation has not been qualified for example
discovery; if the examples are missing, set `SC_COMPOSE_DATA_DIR` to a
directory containing `examples/`. `cargo install` ships the binary only and
requires the same override. The PyPI package provides Python bindings, not
the CLI or its bundled example files.

---

## Status

| | |
|---|---|
| Version | 1.9.0 (latest release) |
| MSRV | Rust 1.94.1 (libraries); Rust 1.98.1 (CLI and wheels) |
| Rust edition | 2024 |
| Platforms | macOS, Linux, Windows |
| Stability | stable 1.7 release line |

---

## Documentation

- [docs/requirements.md](docs/requirements.md) — normative behavior, JSON schemas, exit codes
- [docs/architecture.md](docs/architecture.md) — library module layout, crate boundary
- [docs/error-code-registry.md](docs/error-code-registry.md) — stable `ERR_*` diagnostic codes
- [docs/publishing.md](docs/publishing.md) — release procedures for integrators
- [docs/git-workflows.md](docs/git-workflows.md) — branching and review rules
- [docs/cross-platform-guidelines.md](docs/cross-platform-guidelines.md) — platform testing rules
- [docs/atm-adapter-notes.md](docs/atm-adapter-notes.md) — adapter boundary and integration
- [crates/sc-compose/docs/manual/bead.md](crates/sc-compose/docs/manual/bead.md) — Beads workflow composition guide (`sc-compose help bead`)
- [docs/adrs/0023-beads-attach-and-by-path-pour.md](docs/adrs/0023-beads-attach-and-by-path-pour.md) — attach and graph pour design
- [crates/sc-compose/docs/manual/README.md](crates/sc-compose/docs/manual/README.md) — bundled CLI feature manuals, also available via `sc-compose help <topic>`
- [RELEASING.md](RELEASING.md) — step-by-step release checklist
- [docs/repowise/README.md](docs/repowise/README.md) — code health analysis pipeline and regeneration

---

## Why sc-compose?

Prompt files drift across repos, tasks, and runtimes. Teams end up with several
copies of the same prompt: `.claude/agents/foo.md`, `.codex/agents/foo.md`, a
Slack paste, a gist, and a shell-history version. Those copies diverge. Agent
behavior diverges with them. Debugging turns into prompt diffing.

`sc-compose` treats prompts as source code you compose, not text you copy.
Compose once. Render deterministically. Keep shared fragments in one place and
include them by reference. Pass task context as variables. Validate required
inputs at render time so missing data fails fast instead of being guessed.

The workspace provides three packages:

- **sc-composer** — a Rust library with the render, include-expansion, validation, and diagnostics pipeline
- **sc-compose** — a CLI wrapper over the library for scripts, shells, and agent-invocable workflows
- **sc-compose (PyPI)** — Python native extension for `pip install`

All three are standalone. None is coupled to any particular orchestration
system.

---

## CLI Reference

| Command | What it does |
|---------|-------------|
| `render` | Render a template or resolved profile to stdout or a file |
| `resolve` | Print the resolved profile path and search trace |
| `validate` | Expand includes and analyze variables without writing output |
| `frontmatter-init` | Discover referenced variables and prepend minimal frontmatter |
| `init` | Create `.prompts/`, add it to `.gitignore`, and scan templates |
| `observability-health` | Report process-local structured logging health |
| `examples list` | List bundled starter templates |
| `examples <name>` | Render a bundled example with `--var` / `--var-file` |
| `templates list` | List your saved personal templates |
| `templates add <src> [name]` | Save a file or directory to your local template store |
| `templates <name>` | Render a saved template with `--var` / `--var-file` |
| `template-init` | Convert a concrete file into a multi-pass stacked template |
| `verify` | Verify a deployed file matches its multi-pass template source |
| `reports init` | Create the shared report scaffold and starter catalog |
| `reports smoke` | Render the built-in smoke report fixture |
| `reports finalize` | Materialize metadata and archives for producer-owned outputs |
| `reports render-spec` | Render a semantic report spec into shared artifacts |
| `reports index` | Summarize current latest report artifacts |
| `reports verify` | Verify required report evidence is present |
| `reports publish-manifest` | Write machine-readable publish handoff manifest |
| `bead render` / `validate` | Render a Beads formula template; `validate` also runs `bd cook --dry-run` |
| `bead preview-pour` / `pour` | Plan, then create a new Beads workflow from a rendered formula |
| `bead preview-attach` / `attach` | Plan, then add a workflow under an existing bead (re-runnable) |

Key flags:

| Flag | Purpose |
|------|---------|
| `--mode <file\|profile>` | Template lookup mode (default: `file`) |
| `--kind <agent\|command\|skill>` | Profile kind in profile mode |
| `--agent <name>` | Profile name in profile mode |
| `--runtime <claude\|codex\|gemini\|opencode>` | Runtime selector |
| `--file <path>` | Template path in file mode |
| `--var key=value` | Input variable (repeatable) |
| `--var-file <path>` | JSON/YAML variable file (`-` for stdin) |
| `--env-prefix <PREFIX_>` | Absorb env vars matching prefix |
| `--guidance <text>` / `--guidance-file <path>` | Append guidance block |
| `--prompt <text>` / `--prompt-file <path>` | Append user prompt block |
| `--output <path>` | Write rendered output to file |
| `--append <path>` | Append the rendered JSON object as one line to a JSON-lines file |
| `--dry-run` | Report without modifying files |
| `--json` | Machine-readable output with diagnostics envelope |
| `--strict` | Fail on undeclared referenced variables |
| `--all` | Render all passes (multi-pass templates) |
| `--pass N --var ...` | Per-pass variable inputs |

Run `sc-compose <command> --help` for the full flag surface.

---

## Resolver Search Chains

| Runtime | Agents | Commands | Skills |
|---------|--------|----------|--------|
| Claude | `.claude/agents`, `.agents/agents` | `.claude/commands`, `.agents/commands` | `.claude/skills`, `.agents/skills` |
| Hermes | `.hermes/agents`, `.agents/agents`, `.claude/agents` | `.hermes/commands`, `.agents/commands`, `.claude/commands` | `.hermes/skills`, `.agents/skills`, `.claude/skills` |
| Codex | `.codex/agents`, `.agents/agents`, `.claude/agents` | `.codex/commands`, `.agents/commands`, `.claude/commands` | `.codex/skills`, `.agents/skills`, `.claude/skills` |
| Gemini | `.gemini/agents`, `.agents/agents`, `.claude/agents` | `.gemini/commands`, `.agents/commands`, `.claude/commands` | `.gemini/skills`, `.agents/skills`, `.claude/skills` |
| OpenCode | `.opencode/agents`, `.agents/agents`, `.claude/agents` | same pattern | same pattern |

Claude is the universal fallback because it is the most common author target in
practice.

---

## Contributing

`main` is protected. Create feature branches from `develop` and follow
[docs/git-workflows.md](docs/git-workflows.md) for branching and review rules.
Adhere to the Pragmatic Rust Guidelines for code style.

## License

MIT. See [LICENSE](LICENSE).
