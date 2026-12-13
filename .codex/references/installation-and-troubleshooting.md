# Installation and troubleshooting

CLIs this skill needs: `bd` (1.3.0 or newer), `git`, `gh` with the `gh stack` extension, `sc-compose`, `atm`, `atm-bd`.

## Check First

```bash
for c in bd git gh sc-compose atm atm-bd; do command -v "$c" && "$c" --version; done
gh stack --version
```

Skip installation for any CLI this finds.

## Find Existing Install

Claude Code's shell may not share PATH with the interactive shell. Look in the common locations before installing:

```bash
for c in bd gh sc-compose atm atm-bd; do
  for p in "$HOME/.local/bin/$c" "$HOME/.cargo/bin/$c" "/opt/homebrew/bin/$c" "/usr/local/bin/$c"; do
    [ -x "$p" ] && echo "Found $c at: $p" && break
  done
done
```

If found off PATH, use the full path or `export PATH="<dir>:$PATH"` for the session.

## Install

Follow each tool's own instructions; this file does not restate them.

| CLI | Source |
|---|---|
| `bd` | https://github.com/gastownhall/beads |
| `gh` | https://cli.github.com |
| `gh stack` | https://github.com/github/gh-stack |
| `git` | the platform's package manager |
| `sc-compose` | https://github.com/randlee/sc-compose |
| `atm` | https://github.com/randlee/atm-core |
| `atm-bd` | https://github.com/randlee/atm-bd |

## Minimum Version

`bd` 1.3.0. `atm` 1.7.2, the first released with a working `atm cron trigger` (the close hook fires it). `atm-bd` 0.25.19 (pyproject `atm-bd>=0.25.19`): 0.25.16 added the phase-scoped bead reader `atm_bd.bd.Bd.phase`; 0.25.18 makes an extra `bd` read at capacity that the cron diagram does not have (removed in 0.25.19). No minimum is known for the others; none is claimed.

## PATH Troubleshooting

A CLI that works in a terminal and is missing here is a PATH difference: shell init files are not read. Export the directory for the session, as above.

## Validation

```bash
bd version && git --version && gh --version && gh stack --version && sc-compose --version && atm --version && atm-bd --version
```

## Known Issues

- The build tool chosen by a non-default shell can differ from the default shell's (seen in run 1: a second shell picked an older compiler). Run builds in the default shell.
