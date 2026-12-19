//! Legacy YAML lexical depth behavior retained for wave-1 compatibility.
//! The block-indent heuristic has observable false positives and differs from
//! flow/seed limits; unifying those outcomes belongs to Z3.3.

use super::super::pipeline::MAXIMUM_NESTING_DEPTH;
use super::{ComposeError, ERRORS};
use crate::messages::YAML_NESTING_DEPTH;

pub(super) fn validate_parse_depth(source: &str) -> Result<(), ComposeError> {
    let mut block_indents = Vec::new();
    let mut flow = crate::nesting::Nesting::default();

    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        if block_indents.last().is_none_or(|last| indent > *last) {
            block_indents.push(indent);
        } else {
            while block_indents.last().is_some_and(|last| indent < *last) {
                block_indents.pop();
            }
            if block_indents.last().is_none_or(|last| indent > *last) {
                block_indents.push(indent);
            }
        }
        if block_indents.len().saturating_sub(1) > MAXIMUM_NESTING_DEPTH {
            return Err(ERRORS.input_limit.error(sc_error::fill(
                YAML_NESTING_DEPTH,
                &[&MAXIMUM_NESTING_DEPTH],
            )));
        }

        if flow
            .excessive_depth(trimmed, MAXIMUM_NESTING_DEPTH, crate::nesting::Syntax::Yaml)
            .is_some()
        {
            return Err(ERRORS.input_limit.error(sc_error::fill(
                YAML_NESTING_DEPTH,
                &[&MAXIMUM_NESTING_DEPTH],
            )));
        }
    }
    Ok(())
}
