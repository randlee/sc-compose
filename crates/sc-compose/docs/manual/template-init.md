# sc-compose template-init

When you have a concrete document and want to make it reusable, use
`template-init` to turn it into a pass-aware sc-compose template. It records
the values you identify, adds frontmatter, and writes the template back to the
same file; use `--dry-run` when you want to review the proposed change first.

## Basic usage

```text
sc-compose template-init FILE [OPTIONS]
```

At least one pass group is required. Start each group with `--pass N`, then
provide one or more `--var KEY=VALUE` replacements and optional `--var-file
PATH` inputs. Pass number `0` is normalized to the default pass. `--force`
allows rewriting a file that already has frontmatter. `--json` emits the
changed path, variable list, and change status in the standard envelope.

Examples:

```shell
sc-compose template-init config.json \
  --pass 1 --var service=api --var region=us-west
sc-compose template-init prompt.md --pass 1 --var name=Ada --dry-run
sc-compose template-init config.json --pass 1 --var service=api \
  --json --force
```

JSON templates keep replacements as JSON values so a subsequent render can
round-trip strings and structured values without adding a second layer of
quoting. The command is intentionally in-place; copy the concrete source if
you need to preserve it.

## Common failures

- `ERR_USAGE` identifies a malformed pass group; `ERR_ARGUMENT` identifies
  invalid variable entries, names, or replacement values. Malformed template
  frontmatter reports `ERR_CONFIG_PARSE`.
- A missing template reports `ERR_RESOLVE_NOT_FOUND`; filesystem access failures
  use `ERR_IO`, and non-UTF-8 contents use `ERR_CONFIG_READ`. Inspect the
  affected path before retrying.
- `ERR_CONFIG_READONLY` means the file already contains frontmatter or cannot
  be rewritten; use `--force` only when replacing existing metadata is
  intended.
- Template parser and validation errors retain their specific validation or
  render diagnostic code.

For automation, combine `--json` with `--dry-run` to preview the exact file
impact before allowing an in-place write.
