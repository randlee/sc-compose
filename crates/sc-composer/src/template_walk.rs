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
    predicate: impl Fn(&Path) -> bool,
    scope: Scope,
) -> Result<Vec<PathBuf>, ScanError> {
    discover_with_reader(root, predicate, scope, &mut |directory| {
        std::fs::read_dir(directory)
    })
}

fn discover_with_reader(
    root: &Path,
    predicate: impl Fn(&Path) -> bool,
    scope: Scope,
    reader: &mut impl FnMut(&Path) -> std::io::Result<std::fs::ReadDir>,
) -> Result<Vec<PathBuf>, ScanError> {
    let mut walker = Walker {
        root,
        predicate,
        scope,
        reader,
        visited: BTreeSet::new(),
        files: Vec::new(),
    };
    walker.visit(root)?;
    walker.files.sort();
    Ok(walker.files)
}

struct Walker<'a, P, R> {
    root: &'a Path,
    predicate: P,
    scope: Scope,
    reader: &'a mut R,
    visited: BTreeSet<PathBuf>,
    files: Vec<PathBuf>,
}

impl<P, R> Walker<'_, P, R>
where
    P: Fn(&Path) -> bool,
    R: FnMut(&Path) -> std::io::Result<std::fs::ReadDir>,
{
    fn visit(&mut self, directory: &Path) -> Result<(), ScanError> {
        let failure = |source| ScanError {
            path: directory.to_path_buf(),
            source,
        };
        let canonical = std::fs::canonicalize(directory).map_err(failure)?;
        if !self.visited.insert(canonical) {
            return Ok(());
        }
        let mut entries = (self.reader)(directory)
            .map_err(failure)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(failure)?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let kind = entry.file_type().map_err(failure)?;
            if kind.is_dir() || kind.is_symlink() && path.is_dir() {
                if !self.scope.excludes(self.root, &path) {
                    self.visit(&path)?;
                }
            } else if (kind.is_file() || kind.is_symlink()) && (self.predicate)(&path) {
                self.files.push(path);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Scope, discover_with_reader};

    #[test]
    fn scan_failure_names_the_failing_nested_directory() {
        let root = tempfile::tempdir().unwrap();
        let nested = root.path().join("nested");
        std::fs::create_dir(&nested).unwrap();
        let error = discover_with_reader(root.path(), |_| true, Scope::Init, &mut |directory| {
            if directory == nested {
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
}
