//! Shared deterministic discovery of template files.

use std::path::{Path, PathBuf};

const EXCLUDED_DIRECTORIES: &[&str] = &[".git", "target", "reports", ".sc"];

pub(crate) fn discover(
    root: &Path,
    predicate: impl Fn(&Path) -> bool,
) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    visit(root, &predicate, &mut files)?;
    files.sort();
    Ok(files)
}

fn visit(
    directory: &Path,
    predicate: &impl Fn(&Path) -> bool,
    files: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if !EXCLUDED_DIRECTORIES
                .iter()
                .any(|name| entry.file_name() == *name)
            {
                visit(&path, predicate, files)?;
            }
        } else if (kind.is_file() || kind.is_symlink() && path.is_file()) && predicate(&path) {
            files.push(path);
        }
    }
    Ok(())
}
