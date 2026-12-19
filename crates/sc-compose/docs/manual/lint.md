# sc-compose lint

Check templates for template-contract findings without rendering output.

## Usage

```text
sc-compose lint [TEMPLATE ...] [--root ROOT] [--json]
```

With one or more `TEMPLATE` paths, lint those templates under `--root` using
the template analyzer. Without a template, lint runs the repository
`template-contracts` sweep under `--root` and writes its report under
`reports/latest/sc-lint/`. The default root is the current directory.

Text output summarizes the result. With `--json`, the standard envelope
contains the result in `payload`. Named checks report findings in the
top-level `diagnostics`; the repository sweep reports them in
`payload.diagnostics`. Named checks include `payload.valid`; the sweep includes `command_id`,
`target`, `outcome`, `exit_status`, `findings_count`, `report`, and
`raw_payload`.

Exit status is 0 when the check passes, 2 for findings or validation failures,
and 3 for usage or configuration errors. Inspect diagnostic codes and source
locations for details.
