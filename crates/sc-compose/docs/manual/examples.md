# sc-compose examples

Reach for `examples` when you want to explore a known-good template, learn the
rendering workflow, or produce a bundled example without assembling a pack
yourself. It lists and renders the example packs shipped with sc-compose. A
pack is selected by name; the bundled data directory can be overridden with
`SC_COMPOSE_DATA_DIR` when testing a checkout or a custom installation.

## Usage

List available packs (both forms print the same output and exit successfully):

```text
sc-compose examples [--json]
sc-compose examples list [--json]
```

Each entry shows its declared required variables, or the path of its adjacent
`<pack>.sample-vars.json` with the `--var-file` option to pass it. For example,
use the path printed for `sprint-report-html` with
`sc-compose examples sprint-report-html --var-file "<printed path>"`.
Sample inputs are advertised, not loaded automatically. If no variable schema
is available, the listing points to the template to inspect.

JSON entries retain `name` and `path` and add `required_variables` and
`sample_vars`. `required_variables` is null when no valid schema is available;
`sample_vars` is null when no adjacent JSON sample exists. Pass a non-null
`sample_vars` path as the value of `--var-file`.

Render one pack:

```text
sc-compose examples <NAME> [--var <KEY=VALUE>]... [--var-file <FILE>]...
    [--env-prefix <PREFIX>] [--strict]
    [--unknown-var-mode <error|warn|ignore>]
    [--output <PATH>] [--guidance <TEXT>] [--guidance-file <FILE>]
    [--prompt <TEXT>] [--prompt-file <FILE>] [--json] [--dry-run]
```

`--var` and `--var-file` provide inputs; a var-file must contain a JSON or
YAML object. `--env-prefix` imports matching environment variables, while
`--strict` and `--unknown-var-mode` control undeclared and extra-variable
diagnostics. Rendered content goes to stdout unless `--output` is supplied.
`--guidance` and `--prompt` append blocks to the rendered body, and their
`*-file` forms read those blocks from a file or stdin. `--dry-run` reports the
derived output target without writing it. `--json` selects the structured
output envelope.

## Examples

List packs and render the bundled `hello` example:

```console
$ sc-compose examples list
hello
  required variables: name
$ sc-compose examples hello --var name=Casey
Hello Casey!
```

Use a JSON var-file for an example with structured inputs:

```console
$ sc-compose examples pytest-fixture --var-file ./vars.json --output ./fixture.py
```

The bundled `evidence-report` pack renders well-formed XHTML using its sample
variables:

```console
$ sc-compose examples evidence-report --var-file examples/evidence-report.sample-vars.json --output evidence-report.xhtml
```

The bundled `benchmark-summary` and `benchmark-run-report` examples render
self-contained HTML benchmark reports using their advertised sample inputs:

```console
$ sc-compose examples benchmark-summary --var-file "<printed path>" --output report.html
$ sc-compose examples benchmark-run-report --var-file "<printed path>" --output report.html
```

The bundled `release-checklist` pack stops with `ERR_RENDER_RAISED` (exit `2`)
when `channel` is not `stable` or `beta`, and keeps its custom frontmatter data
under `metadata:`:

```console
$ sc-compose examples release-checklist --var version=1.10.0 --var channel=nightly
```

Templates ending in `.html.j2`, `.htm.j2`, `.xml.j2`, or `.xhtml.j2` use
markup auto-escaping.

When running from a checkout, point discovery at the repository data root:

```console
$ SC_COMPOSE_DATA_DIR="$PWD" sc-compose examples list
```

## Common failures

- An unknown pack reports `ERR_CONFIG_PACK_NOT_FOUND`, suggests a close pack
  name when available, and points to `sc-compose examples list`. Matching uses
  pack names and template extensions in filenames or mentioned as `.ext.j2`
  in their contents, so a format such as `xhtml` can lead to an example.
  Equal matches use pack-name order. Suggestions never select or render a
  pack automatically.
- A missing or unusable bundled data root reports `ERR_CONFIG_PARSE`; inspect
  or set `SC_COMPOSE_DATA_DIR`.
- Ambiguous or non-renderable example files report
  `ERR_CONFIG_PACK_NOT_RENDERABLE`. A pack must resolve to one usable
  root-level `.j2` example.
- A missing or unreadable var-file reports `ERR_CONFIG_READ`; malformed
  content reports `ERR_CONFIG_PARSE` or a var-file-specific diagnostic such as
  `ERR_CONFIG_VARFILE`. Render and validation failures retain their own
  diagnostic code and status.
