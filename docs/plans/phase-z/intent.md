# Phase Z intent — draft for Rand approval

## Purpose (verbatim)

> I don't want 'quirks', I want a product that works to spec and is easy to maintain and prove it works.

> the cli should be a thin wrapper so the wheel has all features available the cli has. I expect the wheel to be able to do everything the cli does + additional things.

> I want a well thought through plan with clear documentation/rules backing decisions that remove duplicate code, duplicate information conflicting information.

Source: Rand, arch-comp session, 2026-12-13.

## Why a restart

Phase Y (196 commits, never stacked, never CI'd, waves 1 and 3–5 without a
wave-end) is not landing on develop (Rand, via team-lead 01M9RHMF2WVVHPNEAMFZBG5Z4X).
Phase Z starts from develop. Evaluation: `/Users/randlee/.config/atm/share/sc-compose/eval-arch-comp.md`.

## Target

The architecture in `.sc/hexide/context.md` (PR #1187): libraries own behavior;
the CLI and bindings are thin adapters; the wheel is a superset of the CLI;
contract = codes, exit status, `--json` fields and record-stated behavior.

## Waves (Rand, via team-lead 01M9RQYHASR9X81333J869NKNW)

1. Cleanup: CLI logic into the libraries, wheel at CLI parity, the
   sc-compose-config rewrite (the F2 wrapper was phase-y-only code, absent on develop; nothing to rewrite), old-output parity pins dropped.
2. Later waves: phase-y's trusted defect fixes, re-applied with
   baseline-failing tests, plus open defects that still apply after cleanup.

Every wave is a stacked PR with CI and gets an aggressive wave-end before the
next pour. Nothing is poured before full plan review and Rand's approval.

## Non-goals

- New features beyond wheel parity.
- Carrying phase-y simplification beads or parity tests forward.

## Open conflict for Rand

Phase U anchor: "schema-less templates render byte-identical to v1.7.0 except
genuine bugs" (01M6JAKMVZ5RXHGS45A59P45G6). Does it still bind, given "no quirks"
and "message wording is not contract"? Proposed: it binds rendered template
output only, not diagnostics.
