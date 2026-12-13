# sc-composer-beads

`sc-composer-beads` is the host-neutral Rust library for rendering a Beads
formula template with `sc-composer`, validating it with the authoritative
`bd` executable, and returning a versioned receipt. It does not parse Beads
formula syntax or access a Beads database directly.

The public request and receipt contract is `sc-compose/beads/v1`; see
ADR-0021 in the repository documentation for the stable protocol and safety
requirements.

## API compatibility note

The next release replaces all `execute_bead_request*` and
`execute_graph_revision*` convenience exports with `execute(request, execution)`.
`BeadExecution::default()` selects default rendering options and the production
runner. Set its `options`, `revision`, `runner`, or `diagnostics` fields as needed;
`..Default::default()` supports specifying only the relevant fields. An explicit
revision preserves graph target and database safety policy and forwards typed
diagnostics, including refusals.

The `render` module, `BeadGraph::new`, and `GraphApplyPartial::new` are also no
longer public. Formula rendering is available through a request with the
`render` operation. These breaking Rust API removals ship without a version bump.
