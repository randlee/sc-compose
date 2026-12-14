use std::path::{Path, PathBuf};

use super::super::path_containment::{Canonicalization, canonicalize_within_roots};
use crate::DiagnosticCode;
use crate::error::{ComposeError, IncludeError};
use crate::types::ConfiningRoot;

pub(super) fn resolve_include_path(
    include_target: &str,
    containing_file: &Path,
    root: &Path,
    allowed_roots: &[ConfiningRoot],
    stack: &[PathBuf],
) -> Result<PathBuf, ComposeError> {
    let relative_candidate = containing_file
        .parent()
        .unwrap_or(root)
        .join(include_target);
    match canonicalize_include(&relative_candidate, root, allowed_roots, stack) {
        Ok(path) => return Ok(path),
        Err(error) if error.code() == Some(DiagnosticCode::ErrIncludeNotFound) => {}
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
) -> Result<PathBuf, ComposeError> {
    let root = ConfiningRoot::from_path_buf(root.to_path_buf());
    match canonicalize_within_roots(candidate, &root, allowed_roots) {
        Ok(Canonicalization::Existing(canonical)) => Ok(canonical),
        Ok(Canonicalization::Missing { candidate, source }) => {
            use crate::diagnostics::{
                FilesystemOperation, classify_filesystem_error, filesystem_error_code,
                filesystem_error_message,
            };
            let class = classify_filesystem_error(&candidate, &source);
            let code = filesystem_error_code(class, FilesystemOperation::IncludePath);
            let message =
                filesystem_error_message(&candidate, class, FilesystemOperation::IncludePath);
            Err(IncludeError::new(code, message, stack.to_vec())
                .with_source(source)
                .into())
        }
        Err(escape) => Err(IncludeError::new(
            DiagnosticCode::ErrIncludeEscape,
            format!(
                "include path escapes confinement root: {}",
                display_escape_path(&escape.candidate).display()
            ),
            stack.to_vec(),
        )
        .into()),
    }
}

pub(super) fn display_escape_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(canonical) = path.canonicalize() {
            return canonical_display_with(&canonical, Path::canonicalize);
        }
    }
    path.to_path_buf()
}

#[cfg(windows)]
fn canonical_display_with(
    path: &Path,
    canonicalize: impl FnOnce(&Path) -> std::io::Result<PathBuf>,
) -> PathBuf {
    use std::ffi::OsString;
    use std::path::{Component, Prefix};
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return path.to_path_buf();
    };
    let mut shortened = match prefix.kind() {
        Prefix::VerbatimDisk(drive) => PathBuf::from(format!("{}:\\", char::from(drive))),
        Prefix::VerbatimUNC(server, share) => {
            let mut prefix = OsString::from(r"\\");
            prefix.push(server);
            prefix.push(r"\");
            prefix.push(share);
            prefix.push(r"\");
            PathBuf::from(prefix)
        }
        _ => return path.to_path_buf(),
    };
    for component in components {
        if !matches!(component, Component::RootDir) {
            shortened.push(component.as_os_str());
        }
    }
    if canonicalize(&shortened).ok().as_deref() == Some(path) {
        shortened
    } else {
        path.to_path_buf()
    }
}

#[cfg(all(test, windows))]
mod display_tests {
    use super::*;

    #[test]
    fn canonical_disk_path_round_trips() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("outside.md");
        std::fs::write(&file, "outside").unwrap();
        let canonical = file.canonicalize().unwrap();
        let displayed = display_escape_path(&canonical);
        assert!(!displayed.to_string_lossy().starts_with(r"\\?\"));
        assert_eq!(displayed.canonicalize().unwrap(), canonical);
    }

    #[test]
    fn generated_unc_path_requires_a_matching_round_trip() {
        let canonical = Path::new(r"\\?\UNC\server\share\outside.md");
        let displayed = canonical_display_with(canonical, |path| {
            assert_eq!(path, Path::new(r"\\server\share\outside.md"));
            Ok(canonical.to_path_buf())
        });
        assert_eq!(displayed, Path::new(r"\\server\share\outside.md"));
        let retained =
            canonical_display_with(canonical, |_| Err(std::io::Error::other("controlled")));
        assert_eq!(retained, canonical);
    }
}
