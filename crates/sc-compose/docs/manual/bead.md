# Beads formula composition

`sc-compose bead` turns sc-compose templates into Beads work: it renders a
formula template, checks it with `bd`, and creates beads from it. Commands
accept a complete `sc-compose/beads/v1` JSON request; `pour` also accepts a
direct formula and repeated `--var` arguments. The same manual is available with
`sc-compose help bead`. For plan revisions, see `sc-compose help repour` and
`sc-compose help repour-strategy`.

```text
sc-compose bead render         --request request.json [--json]
sc-compose bead validate       --request request.json [--json]
sc-compose bead preview-pour   --request request.json [--json]
sc-compose bead pour           --request request.json [--json]
sc-compose bead pour           FORMULA [--var KEY=VALUE ...] [--json]
sc-compose bead repour         FORMULA --root BEAD_ID [--var KEY=VALUE ...] [--dry-run] [--allow-uncommitted] [--json]
sc-compose bead repour         --request request.json [--dry-run] [--allow-uncommitted] [--json]
sc-compose bead preview-attach --request request.json [--json]
sc-compose bead attach         --request request.json [--json]
```

The subcommand determines `operation`. Select `--render-by bd` for the legacy
bd-owned renderer; the default is `--render-by sc-compose`. Use `--strict`
to enable undeclared-variable validation for templates declaring a schema.
`bd` 1.3.1 is the supported version and
must be on `PATH` (or named by `bd_executable`) for every operation except
`render`; sc-compose does not probe the version.

## Which operation do I need?

| Goal | Operation |
|---|---|
| Produce the formula file only | `render` |
| Check that `bd` accepts the rendered formula | `validate` |
| Create a new workflow (a new root bead with its steps) | `preview-pour`, then `pour` |
| Add a workflow under a bead that already exists, safely re-runnable | `preview-attach`, then `attach` |
| Apply an updated plan to existing beads | `repour` |

The `preview-*` operations never write to Beads; run them first and read the
receipt. `pour`, `attach` and `repour` write, and only with the exact authorization value
`CreatePersistentBeads`. The direct `bead pour FORMULA` command supplies this
value itself: invoking that command authorizes creation of persistent beads.
Direct `repour` likewise authorizes its planned writes; use `--dry-run` first.
The JSON request form must provide the value explicitly. Direct-form discovery
uses `bd` on `PATH`; `bd_executable` belongs to the mutually exclusive JSON
request form.

## Two ways to build structure

sc-compose renders the formula before `bd` sees it, so structure can be built
in either of two places:

- **In the sc-compose template (recommended).** Loops, conditionals and
  includes run at render time and produce a flat list of steps with every
  value filled in. This is how `attach` and graph-mode `pour` work: `bd`
  receives the finished formula and runs none of its own substitution.
- **In Beads' formula language.** Beads `vars`, `{{ name }}` placeholders,
  `extends`, `loop`, `expand`, `condition` and `gate` are evaluated by `bd`.
  Use registry pour (below) for formulas written this way.

In the default mode, both `{{ name }}` and `{{{ name }}}` expressions are
rendered once by sc-compose; caller values containing delimiters remain data.
In `--render-by bd` mode, triple braces are sc-compose expressions and
ordinary double braces are left for bd.

For example, `examples/beads/plan-fix.formula.toml.j2` defines `review` and
`fix` steps. From the workspace root, run:

```sh
sc-compose bead pour examples/beads/plan-fix.formula.toml.j2 \
  --var plan=phase-v --var finding=EDGE-1 --var 'literal={{ evidence }}'
```

The advanced renderer produces a review titled `Review EDGE-1`, a fix titled
`Fix EDGE-1`, and the declared fix-to-review dependency. The evidence text
`{{ evidence }}` stays literal. Inspect the returned bead ids with `bd show`.
For an existing registry formula using bd's own `[vars]` declarations, use
`sc-compose bead pour --request request.json --render-by bd`; a request with
`bead_variables: {"release_name":"1.5.0"}` passes `--var release_name=1.5.0`
to bd. The installed bd version determines native substitution; bd 1.3.1
retains the padded `Release {{ release_name }}` title in this example.

## The request

```json
{
  "schema": "sc-compose/beads/v1",
  "operation": "attach",
  "working_directory": "/work/project",
  "template": "workflows/release.formula.toml.j2",
  "rendered_formula": "/work/project/build/release-1.4.formula.toml",
  "formula_name": "release",
  "compose_variables": {"version": "1.4.0", "reviewers": ["api", "cli"]},
  "bead_variables": {},
  "parent": "proj-42",
  "ref": "release",
  "relations": [],
  "pour_authorization": "CreatePersistentBeads"
}
```

| Field | Required | Meaning |
|---|---|---|
| `schema` | yes | Always `sc-compose/beads/v1`. |
| `operation` | yes | Set by the subcommand. |
| `working_directory` | yes | Absolute workspace root. Templates and rendered formulas must stay inside it; symlinks out of it are refused. |
| `template` | yes | The `.formula.toml.j2` or `.formula.json.j2` template, relative to `working_directory`. |
| `rendered_formula` | yes | Where the rendered `.formula.toml` / `.formula.json` is written. Any existing directory inside `working_directory`; no Beads `formulas/` directory is needed. |
| `formula_name` | for `pour` and `preview-pour` | The formula's name in the active registry. Optional for the other operations; only `attach` and `preview-attach` require the portable name grammar. |
| `compose_variables` | yes (may be `{}`) | Structured JSON values for the template (`{{{ ... }}}`, loops, conditionals). |
| `bead_variables` | yes (may be `{}`) | Scalar strings rendered by sc-compose in default mode; bd-owned mode passes them as `--var` for registry pour and refuses them for attach and graph pour. |
| `bd_executable` | no | Path to `bd`; default `bd` on `PATH`. |
| `pour_authorization` | for `pour`, `attach` and `repour` | Exactly `CreatePersistentBeads`. |
| `parent` | attach and repour | Attach parent or the original pour root for repour. |
| `ref` | attach or attached-plan repour | Name of this attachment, `[A-Za-z0-9_-]{1,32}` (no `.`; `-` is allowed, for example `qa1-f1-r1`). |
| `relations` | no | Extra edges; attach operations and graph pour only. See "Linking to existing beads". |

## render and validate

`render` writes the rendered formula and nothing else. `validate` renders, then
runs `bd cook <rendered_formula> --dry-run`, which checks the formula with
Beads' own parser and writes nothing.

## pour: create a new workflow

Where the rendered formula lives decides how it is poured, and the receipt's
`pour_mode` reports which one ran:

- **Registry pour** (`pour_mode: "registry"`): the rendered formula is in the
  active Beads registry, `<beads dir>/formulas/<formula_name>.formula.toml`
  (or `.json`). It pours by name with `bd mol pour`, exactly as earlier
  releases did, and `bead_variables` are passed as `--var`. Use this when the
  formula relies on Beads `vars`, `loop`, `expand` or `gate`. A same-name TOML
  and JSON pair in the registry is refused as ambiguous.
- **Graph pour** (`pour_mode: "graph"`): the rendered formula is anywhere else
  inside `working_directory`, for example `build/`. sc-compose reads it through
  `bd cook <path> --json`, writes a graph plan beside it
  (`<rendered_formula>.graph.json`, only when there is something to create),
  and creates a new root bead of type
  `molecule` plus one child per step, with all edges, in a single `bd create
  --graph` transaction. The root shows up in `bd mol show` like any poured
  molecule. An untargeted `pour` creates a new workflow with new ids. A pour against an
  explicit existing target refuses a changed plan with `BEADS_GRAPH_CONFLICT`,
  explaining the change and naming `repour` in human and JSON recovery.
  `pour --dry-run` and `preview-pour` predict the same conflict without writes.

```shell
sc-compose bead preview-pour --request pour.json --json   # plan and validate; no writes
sc-compose bead pour         --request pour.json --json   # create
```

## repour: update an already poured plan

`repour` takes an edited plan to the beads that `pour` or `attach` already
created. A pour is targeted by its original root (`--root`, or `parent` in a
request); an attachment by the same `parent` and `ref` in a request file.

- Explicit plan-owned fields (title, description, design, acceptance criteria,
  priority, declared labels and plan metadata) update existing beads, including
  closed or in-progress beads. Unspecified fields and unrelated user metadata
  are retained.
- Ids and runtime state (status, notes, assignee and close state) are preserved.
  A closed bead stays closed even if its acceptance criteria change.
- Missing nodes and declared edges are added, including edges between existing
  beads. Obsolete internal edges, whose endpoints both belong to this graph,
  are removed before adding reversed edges.
- Every external edge is retained and reported in either direction. Outside
  gates keep gating the graph; outside beads blocked by it stay blocked.
- Removed nodes keep their status, gain `repour:removed`, and lose obsolete
  internal edges. Both preview and apply list them with a recommended separate
  remove command. Deletion is never automatic; deleting later also deletes
  the bead's edges.
- The plan, target, planned ids, references and edge types are validated before
  writes. Invalid targets and foreign or unowned planned ids are refused.
- Dirty or unknown state across the entire bd database refuses with the exact
  cause and recovery naming `bd dolt commit` and `--allow-uncommitted`. Unknown
  includes an unsupported or failed read-only `bd sql` probe; it is not clean.
- Dry-run and apply report field changes with before/after values and current
  status, removed internal edges, retained external edges, and removed nodes.
  Preview predicts apply only while the graph and inputs remain unchanged.
- One writer per plan is supported. Writes are sequential, not all-or-nothing.
  `BEADS_GRAPH_APPLY_PARTIAL` reports applied and pending work, the failed
  operation and cause, and a rerun hint. Inspect uncertain outcomes; fix the
  cause and rerun the same command to finish. An unchanged replay is a no-op.

```shell
sc-compose bead repour release.formula.toml.j2 --root proj-7 --dry-run --json
sc-compose bead repour release.formula.toml.j2 --root proj-7 --json
sc-compose bead repour --request attach-request.json --dry-run --json
sc-compose bead repour --request attach-request.json --json
```

Use `--allow-uncommitted` only to accept the dirty/unknown database risk; it
does not bypass graph validation or make writes atomic. Commit and sync an
intended database baseline before applying so Dolt history can support
rollback. See `sc-compose help repour` for command and receipt details, and
`sc-compose help repour-strategy` for review, recovery and removed-node cleanup.

## attach: add a workflow under an existing bead

`attach` creates the formula's steps as children of `parent`, with stable ids
`<parent>.<ref>-<step id>`. Given parent `proj-42`, ref `release` and steps
`build`, `verify`, `publish`, it creates `proj-42.release-build`,
`proj-42.release-verify` and `proj-42.release-publish`, each a direct child of
`proj-42`, with `blocks` edges from each step to the steps it `needs`.

A `ref` may contain `-` and a step id may not, so the last `-` always separates
them: ref `qa1-f1-r1` and step `fix` give `<parent>.qa1-f1-r1-fix`.

```shell
sc-compose bead preview-attach --request attach.json --json   # what would be created
sc-compose bead attach         --request attach.json --json   # create
```

Attach is safe to repeat:

- **Re-run:** every bead it created carries provenance metadata
  (`sc_compose_graph`: formula, revision, inputs, parent, ref, step). A bead
  whose provenance matches is reported `existing` and left alone. Running the
  same request again writes nothing (no `bd` write and no plan file) and
  succeeds.
- **Runtime state is preserved:** status, notes, assignee and close state are
  not overwritten. Plan-owned fields may be updated on advanced repour.
- **Changes converge:** advanced repour applies missing nodes and edges and
  changed plan fields. Foreign ownership or conflicting edge types refuse
  before any write. An interrupted apply can be rerun to finish it.
- **A failed read is never "absent":** sc-compose treats a bead as missing
  only when `bd show` says it was not found. Any other `bd` failure while
  reading (a server or permission error, unreadable output) fails the request
  with `BEADS_GRAPH_READ_FAILED` and nothing is written.
- **Scope must agree:** if `compose_variables` also carries `parent` or `ref`
  (for example to print them in step text), the values must equal the
  top-level fields, else `BEADS_GRAPH_SCOPE_MISMATCH`.

To attach one workflow under many parents, loop in your script: one request
per parent, each with its own `parent`. Every request is independent, so an
interrupted loop is simply run again.

## What a formula may contain for attach and graph pour

sc-compose reads the formula through `bd cook <path> --json`, Beads' own
parser, and creates exactly the steps in that parse.

Steps are flat. Allowed step keys: `id`, `title`, `description`, `notes`,
`type`, `priority`, `labels`, `metadata`, `assignee`, `needs`, `depends_on`.
Step ids match `[A-Za-z0-9_]{1,64}`: letters, digits and `_`, no `-` or `.`.
The formula may not declare `vars`; a step may not use `children`,
`condition`, `gate`, `waits_for`, `on_complete` or `expand_vars`; and
formula-level `template`, `compose`, `advice` and `pointcuts` are refused
too. Each is refused with `BEADS_GRAPH_FORMULA_UNSUPPORTED` and a reason,
never silently ignored.

Three Beads constructs are resolved by `bd` while it parses, so sc-compose
only sees what they produce:

| In the formula | What happens |
|---|---|
| `extends` | `bd` merges the base formula's steps, found in its own formula search paths. The merged steps are created like any others. A later change to the base alone is not detected (the revision is the hash of your rendered formula), so attach a changed base under a new `ref`. A base `bd` cannot find fails with `BEADS_COOK_FAILED`. |
| `loop` | `bd` expands it into steps named `<step>.iter<n>.<id>`. The `.` makes them invalid step ids, so the request is always refused with `BEADS_GRAPH_ID_INVALID`. |
| `expand` | `bd` replaces the step with the expansion formula's steps. Ids containing `.` or `-` (the usual `<step>.<id>` pattern) are refused with `BEADS_GRAPH_ID_INVALID`; a missing expansion formula fails with `BEADS_COOK_FAILED`. |

Do not rely on these in attach or graph pour. Write the structure with
template loops, conditionals and includes, where `preview-attach` and
`preview-pour` show exactly what will be created, or use registry pour.

## Recipes

### Release under an epic

Copy `examples/beads/release-under-epic/` into your Beads workspace and create
an epic with `bd create "Release 1.6.1" --type epic --json`. Create `build/`,
then edit the example's `request.json`: set the absolute `working_directory`
and `rendered_formula` paths and the returned epic id as `parent`.

```shell
sc-compose bead preview-attach --request request.json --json
sc-compose bead attach --request request.json --json
sc-compose bead attach --request request.json --json
```

The template creates a build, verify and publish chain under the epic. The
repeat reports the same step-to-id map with `existing` actions and writes
nothing. See the example README for fresh-workspace setup.

### A chain of N steps

`compose_variables`: `{"count": 10}`

```jinja
formula = "batch"
version = 1
type = "workflow"
{% for i in range(1, count + 1) %}
[[steps]]
id = "item_{{{ i }}}"
title = "Process item {{{ i }}} of {{{ count }}}"
{% if i > 1 %}needs = ["item_{{{ i - 1 }}}"]
{% endif %}
{% endfor %}
```

Attached under `proj-42` with `ref: "batch"`, this creates
`proj-42.batch-item_1` ... `proj-42.batch-item_10`, each blocked by the one
before it.

### One review chain per item in a list

`compose_variables`: `{"components": ["api", "cli", "docs"]}`

```jinja
formula = "reviews"
version = 1
type = "workflow"
{% for c in components %}
[[steps]]
id = "{{{ c }}}_review"
title = "Review {{{ c }}}"

[[steps]]
id = "{{{ c }}}_fix"
title = "Address {{{ c }}} review findings"
needs = ["{{{ c }}}_review"]
{% endfor %}

[[steps]]
id = "signoff"
title = "Sign off"
needs = [{% for c in components %}"{{{ c }}}_fix"{% if not loop.last %}, {% endif %}{% endfor %}]
```

### Optional steps

```jinja
{% if security_review %}
[[steps]]
id = "security"
title = "Security review"
needs = ["build"]
{% endif %}
```

### Shared step blocks

Put common steps in a fragment and include it with sc-compose's `@<path>`
include syntax, so many formulas share one definition.

### dev -> sanity -> QA under every sprint

One formula with steps `dev`, `sanity` (needs `dev`) and `qa` (needs
`sanity`); a script runs `attach` once per sprint with `parent` = the sprint
bead and `ref: "chain"`. Each sprint gets `<sprint>.chain-dev`,
`<sprint>.chain-sanity` and `<sprint>.chain-qa`.

## Linking to existing beads

`relations` adds edges that involve at least one step. An endpoint is
`"step:<step id>"` or `"bead:<existing bead id>"`:

```json
"relations": [
  {"from": "step:publish", "to": "bead:proj-17", "type": "blocks"},
  {"from": "bead:proj-90", "to": "step:verify", "type": "validates"},
  {"from": "step:build",   "to": "bead:proj-3",  "type": "related"}
]
```

`from` depends on `to`: the first entry makes `publish` wait for `proj-17`. An
edge from an existing bead adds a dependency only and changes nothing else
about that bead. `type` is any Beads dependency type except `parent-child`,
which is reserved for the hierarchy:
`blocks`, `conditional-blocks`, `waits-for`, `related`, `discovered-from`,
`replies-to`, `relates-to`, `duplicates`, `supersedes`, `authored-by`,
`assigned-to`, `approved-by`, `attests`, `tracks`, `until`, `caused-by`,
`validates`, `delegated-from`.

Refused with `BEADS_GRAPH_RELATION_INVALID`: an unknown step, an edge from a
bead to itself, two `bead:` endpoints, a duplicate of another relation or a
`needs` edge, any relation between a step and the attach `parent`, and a
`bead:` id that does not exist.

### Formula relation sidecars

Attach and graph-pour operations can load an optional sibling named
`<formula>.relations.json` for a `.formula.toml.j2` or `.formula.json.j2`
template. Without a sidecar, requests behave as before. `render` and `validate`
do not read sidecars. The sidecar may contain `relations`, `options`, and an
optional `default_option`; selected option relations are expanded before the
top-level relations. If options are declared, set the Beads variable `option`
in `compose_variables` or provide a valid `default_option`.

For example, this sidecar uses `compose_variables.steps` as a list of step
names and then adds the top-level relation after the selected option's rules:

```json
{
  "default_option": "A",
  "options": {
    "A": {
      "relations": [
        {"from": "step:{each}", "to": "bead:{vars.project}", "type": "related", "each": "steps"}
      ]
    },
    "B": {"relations": []}
  },
  "relations": [
    {"from": "step:verify", "to": "bead:{vars[project]}", "type": "blocks"}
  ]
}
```

Each relation has `from`, `to`, `type`, and optional `each`. Endpoints accept
`{vars[NAME]}` or `{vars.NAME}` scalar substitutions. An `each` variable must
be a list of strings; `{each}` expands once per item and an empty list emits
no edges. Doubled braces escape a literal brace. A malformed sidecar, missing
variable, invalid option, or invalid placeholder returns
`BEADS_RELATION_RULE_INVALID` as a request error (exit `3`) before `bd` runs.
Expanded edges follow any relations already in the request, with exact
duplicates omitted. Registry pours retain their existing refusal for nonempty
relations.

## The receipt

Every operation returns a `sc-compose/beads/v1` receipt: `outcome`
(`succeeded`, `refused` or `failed`), and one entry per stage with the `bd`
argv, exit status, elapsed time and bounded output excerpts. Graph pour and
attach add a `graph` block. Graph JSON commands retain at most 16 MiB of stdout
and 64 KiB of stderr; other Beads commands retain at most 64 KiB per stream.
Exceeding either applicable limit terminates the process tree and reports
`BEADS_PROCESS_OUTPUT_LIMIT` with the actual limit.

Identifier validation refusals also carry an additive `error` object with the canonical
`code`, `message`, `details` (`field`, rejected `value`, and native validation `rule`),
and recovery guidance when available. Invalid attach identifiers produce a refused
receipt with a failed validation stage and exit `2`; malformed requests and missing
persistent-write authorization retain request-error exit `3`. Existing receipt
consumers can continue reading the ordinary receipt fields.

Graph block:

```json
"graph": {
  "mode": "attach",
  "parent": "proj-42",
  "ref": "release",
  "formula": "release",
  "revision": "sha256:...",
  "plan_path": "/work/project/build/release-1.4.formula.toml.graph.json",
  "ids": {"build": "proj-42.release-build", "verify": "proj-42.release-verify"},
  "nodes": [{"step": "build", "id": "proj-42.release-build", "action": "created"}],
  "edges": [{"from": "proj-42.release-verify", "to": "proj-42.release-build", "type": "blocks", "action": "added"}]
}
```

Node actions are `create` (preview) / `created` (applied) / `existing`. Edge
actions are `add` / `added` / `existing`. `plan_path` is present only when the
request had beads to create. `ids` maps every step to its bead id so a planner can dispatch the
work without querying `bd` again.

## Codes

Request errors (exit `3`, no receipt stages): a malformed request,
`BEADS_REQUEST_DESERIALIZATION_FAILED` (including `parent`/`ref` missing on an
attach operation or present on another, `bead_variables` set for an attach
operation, `relations` on `render` or `validate`),
`BEADS_RELATION_ENDPOINT_INVALID` (a relation endpoint lacks its `step:` or
`bead:` prefix; correct that endpoint), `BEADS_UNKNOWN_SCHEMA`, path
and authorization errors such as `BEADS_POUR_AUTH_REQUIRED`, and
`BEADS_RELATION_RULE_INVALID` for an unreadable or invalid formula relation
sidecar.
An invalid `rendered_formula` output path uses `BEADS_OUTPUT_PATH_INVALID`;
its diagnostic identifies the field, supplied path, and parent-directory rule.

A pour only knows whether it is a registry or graph pour after locating the
registry, so two pour mistakes are refused receipts (exit `2`) instead:
`bead_variables` set on a graph pour (`BEADS_GRAPH_FORMULA_UNSUPPORTED`,
reason `bead_variables_set`) and `relations` on a registry pour
(`BEADS_GRAPH_RELATION_INVALID`, reason `registry_pour`). In a graph pour,
`validate` still runs `bd cook --dry-run` as before (the mode is not known
yet); the graph checks above run at the start of the `preview_pour` / `pour`
stage, after `resolve_active_registry` has selected graph mode.

Refused or failed receipts (exit `2`):

| Code | Meaning | What to do |
|---|---|---|
| `BEADS_RELATION_RULE_INVALID` | a formula relation sidecar is unreadable or cannot be expanded | correct its JSON, option, variables, or placeholders |
| `BEADS_GRAPH_PARENT_NOT_FOUND` | `parent` does not exist | create it or name an existing bead |
| `BEADS_GRAPH_ID_INVALID` | invalid parent/bead id, `ref`, or step id; request parsing preserves the typed field and value | fix the identifier according to the rule in the message |
| `BEADS_GRAPH_SCOPE_MISMATCH` | `compose_variables` disagrees with `parent`/`ref` | make them equal, or drop them |
| `BEADS_GRAPH_FORMULA_UNSUPPORTED` | the formula uses a construct graph mode does not take | express it in the template, or use registry pour |
| `BEADS_GRAPH_RELATION_INVALID` | a relation is malformed or names a missing bead | fix the relation |
| `BEADS_GRAPH_CONFLICT` | a planned id is foreign, or a targeted pour has a changed plan | inspect the exact cause; use `repour` for an intended plan revision, never to adopt a foreign bead |
| `BEADS_GRAPH_EDGE_CONFLICT` | an edge exists with another type | inspect it, or change the relation |
| `BEADS_GRAPH_EDGE_MISSING` | legacy bd-owned mode found an absent edge | run the suggested `bd dep add` command, then re-run; advanced repour adds missing edges |
| `BEADS_GRAPH_READ_FAILED` | `bd show` or `bd dep list` failed for a reason other than "not found"; nothing was written | fix the cause shown in the stage output and re-run |
| `BEADS_GRAPH_DIRTY` | the bd database has uncommitted Dolt changes | review and run `bd dolt commit`, or explicitly accept the risk with `--allow-uncommitted` |
| `BEADS_GRAPH_DIRTY_UNKNOWN` | bd could not establish the database dirty state | inspect the exact cause; use `bd dolt commit` where supported or explicitly use `--allow-uncommitted` |
| `BEADS_GRAPH_APPLY_PARTIAL` | sequential repour failed after planning changes | inspect applied and pending work and the failure cause, then rerun the same plan and target |
| `BEADS_GRAPH_APPLY_FAILED` | a graph write (`bd create --graph`, `bd update` or `bd dep add`) failed; earlier writes may have been applied. A local-plan cycle preflight also uses this code with an empty command before writes; nothing was written | fix the cause shown in the stage output and re-run; the run converges |
| `BEADS_GRAPH_APPLY_UNCONFIRMED` | `bd create --graph` exited 0 but its response could not be read or did not match the plan; beads may have been created | before pouring again, run `bd show` on the ids the message lists (or `bd list` for a by-path pour) and reconcile; a retry can create a second molecule |

Earlier codes are unchanged, for example `BEADS_RENDER_FAILED`,
`BEADS_COOK_FAILED`, `BEADS_PREVIEW_POUR_FAILED`, `BEADS_POUR_FAILED` and
`BEADS_FORMULA_REGISTRY_AMBIGUOUS`.

## JSON output and human output

Use `--json` for the standard sc-compose diagnostic envelope. On success its
payload is the receipt. On a request error its payload carries the stable code
and message. Human output is derived from the receipt and does not include the
`bd` version.

Human output includes `pour_mode` for pour operations, one
`<action>: <step> -> <id>` line per graph node, the edge count, and `plan_path`
when a plan was written. A pour root is shown as `_root`; a preview id that bd
has not assigned is shown as `pending`. Missing-edge refusals print each
`bd dep add` recovery command on its own line. A failed stage with a non-empty
`stderr_excerpt` includes that diagnostic on its stage line. Graph failures also
print the core error's structured `details` (such as the affected id or read
cause) and actionable `recovery` guidance. Receipt JSON remains unchanged.

## Troubleshooting

- **`bd` cannot cook in proxied-server mode.** `validate`, graph pour and
  attach read the formula with `bd cook`; use an embedded or external-server
  Beads workspace.
- **A step's `{{ name }}` text appears verbatim.** In attach and graph pour,
  Beads substitution does not run; render the value with `{{{ name }}}`.
- **A re-run says `BEADS_GRAPH_CONFLICT`.** The template, its values or the
  relations changed since the first run. For an intended revision of the same
  graph, review `repour --dry-run` using the original target, then apply with
  `repour`. A new `ref` creates a separate attachment rather than revising the
  original. Inspect the exact reason if the id is foreign or unowned.
- **`bd children <parent>` does not list the steps after `preview-attach`.**
  Preview writes nothing; run `attach`.
- **Files named `.sc-compose-input-*` or `.*.tmp` beside the output.** Every
  `bd cook` reads a private snapshot of the rendered text rather than the
  requested path, so the text that is validated is the text that is planned.
  Receipts and diagnostics show your `rendered_formula` path, never the
  snapshot. Output is written through a temporary `.*.tmp` file and renamed.
  Both are removed when the run ends; a crash or kill (`SIGKILL`, power loss)
  can leave them behind. They are never read again, so delete them.

Request-file read failures use `BEADS_REQUEST_READ_FAILED` (exit 3), with JSON
`details.path`, `details.kind` (for example `NotFound` or `PermissionDenied`), and
recovery guidance. Check the request path, read permissions, and UTF-8 encoding.
A readable file containing malformed JSON retains
`BEADS_REQUEST_DESERIALIZATION_FAILED`.

Malformed request shapes (unknown operation, wrong field type, or missing required
field) and missing persistent-operation authorization are reported before invalid
identifier grammar. They retain usage exit 3. An invalid identifier in an otherwise
well-formed, authorized request keeps its typed `BEADS_GRAPH_ID_INVALID` error; the
subcommand, not the request file's `operation`, decides how it is reported: exit 3
(a request error) for `render`, `validate`, `preview-pour` and `pour`, and a refused
receipt with exit 2 only for `attach` and `preview-attach`. The subcommand likewise
decides whether a legacy (non-portable) `formula_name` is tolerated: it is for every
subcommand except `attach` and `preview-attach`.
