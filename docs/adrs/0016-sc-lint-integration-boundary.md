# ADR-0016: sc-lint Integration Boundary

## Status

Accepted; superseded in part (2026-12-13) by the owner ruling below.

## Supersession (2026-12-13)

Rand ruling 2026-12-13: "We don't add sc-lint to product." and "I question why we are writing sc-lint rust code at all. We should just use sc-lint as a tool." The sc-compose integration decided here (the sc-lint runner, `sc-compose lint`, `CLI.*` classes, report materialization from sc-lint envelopes) is withdrawn. sc-lint remains an installed developer tool run directly via `.sc-lint/` and its target TOMLs. The version-pin and "do not vendor sc-lint utilities" decisions stand only for the installed tool. History below is kept unchanged.

## Context

Phase L makes sc-compose a consumer of the released sc-lint 0.4.0 command
contract. The repository has three packages with a deliberately one-way
dependency graph: the CLI and Python adapter depend on the pure composer
library. The integration must add lint coverage without moving process or
tooling concerns into `sc-composer`, and without creating a second copy of
sc-lint's analyzer or Python runner logic.

## Decision

- Pin the supported external tool to sc-lint `0.8.6` and verify it through
  `sc-lint version --json`.
- Keep sc-lint responsible for analyzer rules, dispatch, findings, and its
  machine-readable envelope. Keep sc-compose responsible for invocation,
  normalization, and report materialization.
- Represent the three package ownership boundaries in canonical TOML under
  `boundaries/`; the inventory must reflect the actual Cargo dependency graph
  and contain no reverse or undeclared edge.
- Install the released sibling backend binaries together through the reusable
  CI setup action. A missing release asset or version mismatch is an
  actionable setup failure, not a fallback to a duplicated local runner.
- Use `CLI.CONFIG_ERROR` for invalid repository/tool configuration and
  `CLI.CAPABILITY_ERROR` for a correctly configured repository whose host lacks
  a required capability. L.2 will make these classes explicit in its result
  type.
- Do not vendor sc-lint's Python utilities. Their consumer-relative `.just/`
  lookup and the resulting packaging gap are recorded against
  [sc-lint #83](https://github.com/randlee/sc-lint/issues/83) for the later
  shared-package/maturin work.

## Consequences

The initial setup is explicit and independently testable. Feature sprints can
run in parallel after L.2 because they consume the same pinned CLI and
boundary contract. A future sc-lint packaging improvement can remove the
consumer-relative utility gap without changing sc-compose's ownership model.
Until then, utility targets must fail with the documented configuration class
rather than silently using a copied implementation.

## References

- [Phase L plan](../phase-L/phase-L-plan.md)
- [sc-lint bootstrap contract](../phase-L/sc-lint-bootstrap-contract.md)
- [sc-lint issue #83](https://github.com/randlee/sc-lint/issues/83)

## Phase V amendment — 2026-11-04

The user selected released sc-lint 0.8.6 and requires migration followed by
fixing existing violations before dependency integration. FR-27 governs this
upgrade. The historical 0.4.0 context above is not the current pin. Verify the
actual installed version and preserve correct ownership records and failures;
do not patch the upstream analyzer or relax enforcement to obtain a pass.

Phase V update (2026-11-05): the owner selected the final v0.8.6 release
(tag commit `6142682313171a7a714edee99942146415329f11`), superseding
the earlier 0.8.5 migration pin. Analyzer and reporting obligations remain.

The publish-kit action at `.github/actions/setup-sc-lint/action.yml` retains
its documented consumer-facing `0.8.4` default as the kit's ecosystem pin.
It is a canonical installed file, so its default is governed by sc-publish.
This repository's CI instead uses `.github/actions/setup-sc-lint-managed`,
which installs the `0.8.6` release selected by the repository configuration.
