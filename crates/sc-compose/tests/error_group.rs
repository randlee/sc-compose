//! An application groups the errors of several libraries without their help.

use sc_error::{Error, error_group};
use std::path::Path;

error_group! {
    /// What a caller that renders one template acts on.
    enum RenderFailure {
        Missing = sc_composer::codes::ERR_RESOLVE_NOT_FOUND,
        Conflict = sc_composer_beads::codes::BEADS_GRAPH_CONFLICT,
        Unreadable = sc_error::standard::ERR_IO,
    }
}

fn exit(error: &Error) -> i32 {
    match RenderFailure::of(error) {
        Some(RenderFailure::Missing) => 4,
        Some(RenderFailure::Conflict) => 5,
        Some(RenderFailure::Unreadable) => 6,
        None => 1,
    }
}

#[test]
fn one_match_handles_errors_from_three_crates() {
    let missing = sc_composer::codes::err_resolve_not_found("page.j2");
    let conflict = sc_composer_beads::codes::beads_graph_conflict("id", "reason");
    let revised = sc_composer_beads::codes::beads_graph_plan_changed("reason", "changes");
    let io = Error::io(Path::new("x"), std::io::Error::other("gone"));
    assert_eq!([&missing, &conflict, &revised, &io].map(exit), [4, 5, 5, 6]);
    assert_eq!(exit(&Error::usage("other")), 1);
}
