use crate::messages::INCLUDE_PATH_ESCAPES;
use sc_error::Error;
use std::path::{Path, PathBuf};

use super::super::path_containment::{Canonicalization, canonicalize_within_roots};
use crate::codes;
use crate::details::include_error;
use crate::types::ConfiningRoot;

pub(super) fn resolve_include_path(
    include_target: &str,
    containing_file: &Path,
    root: &Path,
    allowed_roots: &[ConfiningRoot],
    stack: &[PathBuf],
) -> Result<PathBuf, sc_error::Error> {
    let relative_candidate = containing_file
        .parent()
        .unwrap_or(root)
        .join(include_target);
    match canonicalize_include(&relative_candidate, root, allowed_roots, stack) {
        Ok(path) => return Ok(path),
        Err(error) if error.code() == Some(codes::ERR_INCLUDE_NOT_FOUND) => {}
        Err(error) => return Err(error),
    }

    let root_candidate = root.join(include_target);
    canonicalize_include(&root_candidate, root, allowed_roots, stack)
}

pub(super) fn canonicalize_include(
    candidate: &Path,
    root: &Path,
    allowed_roots: &[ConfiningRoot],
    stack: &[PathBuf],
) -> Result<PathBuf, sc_error::Error> {
    let root = ConfiningRoot::from_path_buf(root.to_path_buf());
    match canonicalize_within_roots(candidate, &root, allowed_roots) {
        Ok(Canonicalization::Existing(canonical)) => Ok(canonical),
        Ok(Canonicalization::Missing { candidate, source }) => {
            let (code, message) = crate::diagnostics::filesystem_failure(
                &candidate,
                &source,
                crate::diagnostics::FilesystemOperation::IncludePath,
            );
            Err(include_error(Error::from_code(code, message), stack)
                .with_class(codes::INCLUDE)
                .with_source(source))
        }
        Err(escape) => Err(include_error(
            codes::err_include_escape(sc_error::fill(
                INCLUDE_PATH_ESCAPES,
                &[&crate::path_utils::display_path(&escape.candidate).display()],
            )),
            stack,
        )),
    }
}
