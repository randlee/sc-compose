# sc-composer-beads

`sc-composer-beads` is the host-neutral Rust library for rendering a Beads
formula template with `sc-composer`, validating it with the authoritative
`bd` executable, and returning a versioned receipt. It does not parse Beads
formula syntax or access a Beads database directly.

The public request and receipt contract is `sc-compose/beads/v1`; see
ADR-0021 in the repository documentation for the stable protocol and safety
requirements.

## API compatibility note

The next release removes public convenience APIs that have no workspace
caller: `render::render_formula`, `execute_bead_request_with_diagnostics`,
`execute_graph_revision`, `execute_graph_revision_with_runner`,
`BeadGraph::new`, and `GraphApplyPartial::new`. Use
`execute_bead_request_with_options` or
`execute_bead_request_with_options_and_diagnostics` for request execution, and
`execute_graph_revision_with_options` or
`execute_graph_revision_with_options_and_runner` for graph revisions. Formula
rendering is available through a request with the `render` operation. These
removals ship without a major version bump.
