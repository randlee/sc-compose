# ADR-0027: Shared Allowed-Roots Configuration

## Status

Accepted (2026-12-12, by Rand Lee). Implementation: phase Z wave 1 (comp-phase-z.2.8).

## Approval provenance

User messages in team-lead session `e8ce04a5-e680-4670-b7b6-dc6aa3900163`,
2026-12-12. Crate arrangement by arch-comp (hexide architecture review), same
day, accepted by the owner ("accept all").

| Decision | Words |
|---|---|
| Settings come from a config file | "I would like it to be in a config file." |
| Use sc-config | "I would like to use sc-config from crates.io" |
| Raise the Rust floor | "upgrade rust version" |
| Project files may add trusted folders | "I need to be able to set trusted folders at the repo level." |
| Project root is the folder holding `.sc/`; peer repos | "repo root would be folder .sc/ is located in. i.e. project folder. we would want to allow access to peer repos i.e. ../atm-core/" |
| sc-compose folders always allowed | "sc-compose global templates and examples folders should be globally enabled by default" |
| Wheel template folders | "I want to set access to atm-bd and hexide-bd wheels. (immediate requirement)" |
| Every deliverable honors it | "any sc-compose tool/wheel deliverable that currently restricts access by location" |
| Missing folder warns | "warn and skip ... I do NOT want error for a config issue (i.e. someone deleted a folder) completely unrelated to what we are doing." |
| Unknown key warns | "warn and ignore" |
| Only where reads are blocked | "This is only necessary for paths that were blocked due to access rights." |
| Drop-in files | "drop-in makes installation easier. i like it." |
| Remaining recommendations | "accept all" |
| Optional overrides: two folders, log root, bd executable | "b" (all four) |

## Context

Reads are confined to the workspace root (FR-4; ADR-0026 D1). A template or
include outside it fails with `ERR_RESOLVE_ESCAPE` or `ERR_INCLUDE_ESCAPE`.
`sc-composer` already accepts extra roots (`ComposePolicy::allowed_roots`, also
in the Python binding) as FR-4 requires, but no deliverable can be configured
to supply them, so templates in peer repositories, installed wheels and global
folders are refused.

`sc-config` (crates.io, sc-runtime) provides layered TOML configuration with
environment overrides, per-value provenance, a fixed layer order and custom
layers (`StandardLayers::insert`). It requires Rust 1.98.1. Objects merge key
by key; arrays are replaced whole (sc-config REQ-CFG-0001).

## Decision

### D1. A leaf crate, `sc-compose-config`, owns configuration

Configuration is file and environment I/O, a driven adapter: it is loaded at
each deliverable's edge, never in the cores. `crates/sc-compose-config`
depends only on `sc-config` (TOML feature) and approved serde/error crates. It
knows the `[allowed_roots]` schema, layer order, drop-ins, path resolution and
provenance, and nothing about templates. It exposes `load_from(start: &Path)`
(and `load(&LoadContext)` for an explicit context), returning `Settings`: the
allowed roots, each `{name, path, source}`, the other path settings, and
warnings. Each wheel projects `Settings` into its own `EffectiveRoots` value.
(Amended 2026-12-14 to the shipped interface; comp-hnh2v.125.)

`sc-composer` and `sc-composer-beads` do not depend on it; they keep taking
roots as data. Every deliverable that confines reads (the `sc-compose` CLI,
the `sc-compose` Python wheel, the `sc-composer-beads` Python wheel, and any
later adapter) calls the loader and passes the paths into the core's existing
roots input. `sc-composer-beads` gains a public `allowed_roots` request field
for this; it has no users, so the change is a release note, not a major
version.

### D2. Layers

Lowest first; later layers override earlier ones:

| Layer | Source |
|---|---|
| defaults | sc-compose's global templates folder and examples folder, computed at runtime from the template store location (`SC_COMPOSE_TEMPLATE_DIR`, `SC_COMPOSE_DATA_DIR`) |
| drop-ins | `~/.sc/sc-compose.d/*.toml`, one layer per file, sorted by name |
| user | `~/.sc/sc-compose.toml`, then `~/.sc/sc-compose.local.toml` |
| project | `<project>/.sc/sc-compose.toml` |
| local | `<project>/.sc/sc-compose.local.toml` (not committed) |
| environment | `SC_COMPOSE__ALLOWED_ROOTS__<NAME>=path` |

`<project>` is the nearest folder, at or above the workspace root, that
contains `.sc/`. The workspace root itself is always allowed and does not come
from configuration. There is no CLI flag. With no files and no variables,
behaviour is exactly as before.

A drop-in is a file a tool's installer writes and owns; installing or
upgrading rewrites only that file, uninstalling deletes it, and no tool edits
another's file or the user's file. sc-compose documents the format; each
tool's own install command writes its file (pip has no post-install hook).

### D3. Format

TOML only:

```toml
[allowed_roots]
atm-core = "../atm-core"
global = "~/templates"
```

A map, not a list, because arrays are replaced: named entries from every
layer combine, and a later layer overrides an entry by reusing its name or
disables it with `false`. A relative path resolves against the folder that
holds the declaring `.sc` directory (the project folder for project and local
files, the home folder for user files and drop-ins); `~` expands to the home
folder. Each root is canonicalized like the workspace root, symlinks included.
Project files may add any folder, inside or outside the repository.

### D4. Problems warn; only a blocked read fails

- A config file that does not parse is skipped with a warning naming the file.
- An unknown key is ignored with a warning naming it.
- An allowed root that does not exist or is not a folder is skipped with a
  warning naming the entry and its source.
- None of these changes the exit code or output of a command that does not
  need the affected root.
- When a read is refused, `ERR_RESOLVE_ESCAPE` and `ERR_INCLUDE_ESCAPE` list
  every effective root with its source, plus any skipped entry, so a missing
  folder is reported where it matters.

Configuration only affects reads that confinement checks; nothing else
changes.

### D5. Optional overrides

The same files and layers may also set four optional top-level keys. Each
replaces today's built-in default; the existing environment variable or flag
still wins over every file:

| Key | Overrides | Environment / flag that still wins |
|---|---|---|
| `templates_dir` | global templates folder | `SC_COMPOSE_TEMPLATE_DIR` |
| `data_dir` | bundled data (examples) folder | `SC_COMPOSE_DATA_DIR` |
| `log_root` | observability log folder | `SC_LOG_ROOT` |
| `bd_executable` | `bd` used by `bead` commands | the request's `bd_executable` |

Paths resolve like `allowed_roots` entries. A value that is not a usable path
is ignored with a warning naming the key and its source, and the built-in
default applies (D4). `templates_dir` and `data_dir` also feed the defaults
layer of `allowed_roots`.

### D6. Scope

Only `allowed_roots` and the D5 keys. Render policy (`--strict`,
`--unknown-var-mode`, JSON escape mode) is never configurable from files:
output must not depend on the machine. No CLI flag, no `config` subcommand, no Python
"effective roots" query, no system-wide layer, no change to sc-config. Writes
(`--output`, `--append`) stay unconfined. `sc-sha` and its adapters are
unaffected. `bead` request outputs keep their `working_directory`
confinement (ADR-0021).

### D7. Rust floor 1.98.1

The workspace moves to Rust 1.98.1 (PR #1168) before the dependency is added.

**Amended 2026-12-24 (Rand; phase ad).** The workspace declares 1.94.1 and CI checks that all its code compiles there.
`sc-config` still declares 1.98.1, so Cargo refuses the crates that link it on an older toolchain and names `sc-config` as
the reason; the library crates that do not link it build on 1.94.1. The CLI and wheels are released with the latest
stable Rust.

## Consequences

- CLAUDE.md gains a boundary rule for `sc-compose-config`, and rules 2, 3 and
  13 allow it; `boundaries/sc-compose-config/` is added.
- The template-store path logic moves from `sc-compose` into
  `sc-compose-config`.
- Python wheels read `~/.sc` implicitly; with no files present this is a no-op.
- A cloned repository's committed `.sc/sc-compose.toml` widens what is read on
  that machine; accepted (D3), and D4 shows the source of every root.
- The template-store and log-root path logic move into `sc-compose-config`.
- `toml` 0.9 (from sc-config) and 0.8 (workspace) are both built until the
  workspace moves to 0.9.
- atm-bd and hexide-bd must write their drop-ins from their install command;
  that change belongs to the atm repository.
