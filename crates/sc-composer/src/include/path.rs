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
    root: &ConfiningRoot,
    allowed_roots: &[ConfiningRoot],
    stack: &[PathBuf],
    resolver_policy: &crate::ResolverPolicy,
) -> Result<PathBuf, sc_error::Error> {
    let relative_candidate = containing_file
        .parent()
        .unwrap_or(root.as_path())
        .join(include_target);
    match canonicalize_include(
        &relative_candidate,
        root,
        allowed_roots,
        stack,
        resolver_policy,
    ) {
        Ok(path) => return Ok(path),
        Err(error) if error.code() == codes::ERR_INCLUDE_NOT_FOUND => {}
        Err(error) => return Err(error),
    }

    let root_candidate = root.as_path().join(include_target);
    canonicalize_include(&root_candidate, root, allowed_roots, stack, resolver_policy)
}

pub(super) fn canonicalize_include(
    candidate: &Path,
    root: &ConfiningRoot,
    allowed_roots: &[ConfiningRoot],
    stack: &[PathBuf],
    resolver_policy: &crate::ResolverPolicy,
) -> Result<PathBuf, sc_error::Error> {
    match canonicalize_within_roots(candidate, root, allowed_roots) {
        Ok(Canonicalization::Existing(canonical)) => Ok(canonical),
        Ok(Canonicalization::Missing { candidate, source }) => {
            Err(include_path_io_error(&candidate, source, stack))
        }
        Err(escape) => Err(resolver_policy.with_root_details(
            include_error(
                codes::err_include_escape(sc_error::fill(
                    INCLUDE_PATH_ESCAPES,
                    &[&crate::path_utils::display_path(&escape.candidate).display()],
                )),
                stack,
            ),
            root.as_path(),
            allowed_roots,
        )),
    }
}

fn include_path_io_error(candidate: &Path, source: std::io::Error, stack: &[PathBuf]) -> Error {
    let (code, message) = crate::diagnostics::filesystem_failure(
        candidate,
        &source,
        crate::diagnostics::FilesystemOperation::IncludePath,
    );
    include_error(Error::from_code(code, message), stack)
        .with_field("path", candidate)
        .with_source(source)
}

#[cfg(test)]
mod tests {
    #[test]
    fn include_filesystem_producers_keep_path_details() {
        let directory = tempfile::tempdir().unwrap();
        let candidate = directory.path().join("controlled");
        for (kind, code) in [
            (
                std::io::ErrorKind::NotFound,
                crate::codes::ERR_INCLUDE_NOT_FOUND,
            ),
            (
                std::io::ErrorKind::PermissionDenied,
                crate::codes::ERR_INCLUDE_PERMISSION_DENIED,
            ),
            (
                std::io::ErrorKind::IsADirectory,
                crate::codes::ERR_INCLUDE_IS_A_DIRECTORY,
            ),
        ] {
            let error = super::include_path_io_error(
                &candidate,
                std::io::Error::new(kind, "controlled OS refusal"),
                &[],
            );
            assert_eq!(error.code(), code);
            let value: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
            assert_eq!(
                value["details"]["path"],
                candidate.to_string_lossy().as_ref()
            );
            assert!(std::error::Error::source(&error).is_some());
        }
    }

    #[test]
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly",
        target_os = "windows"
    ))]
    fn filesystem_loop_producer_keeps_path_detail() {
        let directory = tempfile::tempdir().unwrap();
        let candidate = directory.path().join("controlled");
        let raw = if cfg!(windows) {
            1142
        } else if cfg!(any(target_os = "linux", target_os = "android")) {
            40
        } else {
            62
        };
        let error =
            super::include_path_io_error(&candidate, std::io::Error::from_raw_os_error(raw), &[]);
        assert_eq!(error.code(), crate::codes::ERR_INCLUDE_FILESYSTEM_LOOP);
        let value: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(
            value["details"]["path"],
            candidate.to_string_lossy().as_ref()
        );
    }
}
