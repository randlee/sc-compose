//! Shared deterministic discovery of template files.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(crate) enum Scope {
    Init,
    Lint,
}

impl Scope {
    fn excludes(self, root: &Path, directory: &Path) -> bool {
        match self {
            Self::Init => directory == root.join(".git") || directory == root.join("target"),
            Self::Lint => directory.file_name().is_some_and(|name| {
                [".git", "target", "reports", ".sc"]
                    .iter()
                    .any(|excluded| name == *excluded)
            }),
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("failed to scan directory {path}: {source}")]
pub(crate) struct ScanError {
    pub(crate) path: PathBuf,
    #[source]
    pub(crate) source: std::io::Error,
}

pub(crate) fn discover(
    root: &Path,
    predicate: &dyn Fn(&Path) -> bool,
    scope: Scope,
) -> Result<Vec<PathBuf>, ScanError> {
    discover_with(root, predicate, scope, |directory| {
        std::fs::read_dir(directory)
    })
}

fn discover_with(
    root: &Path,
    predicate: &dyn Fn(&Path) -> bool,
    scope: Scope,
    read: fn(&Path) -> std::io::Result<std::fs::ReadDir>,
) -> Result<Vec<PathBuf>, ScanError> {
    let mut files = Vec::new();
    visit(
        root,
        root,
        predicate,
        scope,
        read,
        &mut BTreeSet::new(),
        &mut files,
    )?;
    files.sort();
    Ok(files)
}

fn visit(
    root: &Path,
    directory: &Path,
    predicate: &dyn Fn(&Path) -> bool,
    scope: Scope,
    read: fn(&Path) -> std::io::Result<std::fs::ReadDir>,
    visited: &mut BTreeSet<PathBuf>,
    files: &mut Vec<PathBuf>,
) -> Result<(), ScanError> {
    let failure = |source| ScanError {
        path: directory.to_path_buf(),
        source,
    };
    if !visited.insert(std::fs::canonicalize(directory).map_err(failure)?) {
        return Ok(());
    }
    let mut entries = read(directory)
        .map_err(failure)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(failure)?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let kind = entry.file_type().map_err(failure)?;
        if kind.is_dir() || kind.is_symlink() && path.is_dir() {
            if !scope.excludes(root, &path) {
                visit(root, &path, predicate, scope, read, visited, files)?;
            }
        } else if (kind.is_file() || kind.is_symlink()) && predicate(&path) {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Scope, discover_with};
    use crate::fs_fixture::temp_root;

    #[test]
    fn scan_failure_names_the_failing_nested_directory() {
        let root = temp_root("walk-scan-failure");
        let nested = root.join("nested");
        std::fs::create_dir(&nested).unwrap();
        let error = discover_with(&root, &|_| true, Scope::Init, |directory| {
            if directory.ends_with("nested") {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "controlled read failure",
                ))
            } else {
                std::fs::read_dir(directory)
            }
        })
        .unwrap_err();
        assert!(
            error.to_string().contains(&nested.display().to_string()),
            "{error}"
        );
        assert!(
            error.to_string().contains("controlled read failure"),
            "{error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn lexically_first_alias_supplies_the_reported_file_path() {
        let root = temp_root("walk-symlink-order");
        let real = root.join("z-real");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("main.j2"), "hello").unwrap();
        let alias = root.join("a-alias");
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        let files = super::discover(&root, &crate::is_j2_template, Scope::Init).unwrap();
        assert_eq!(files, [alias.join("main.j2")]);
    }
}
