use std::path::{Path, PathBuf};

use super::OutputError;

pub(super) fn write_metadata(
    root: &Path,
    relative_path: &Path,
    contents: &[u8],
) -> Result<(), OutputError> {
    crate::path_utils::write_creating_parent(&root.join(relative_path), contents)
        .map_err(OutputError::Write)
}

pub(super) fn archive_artifacts(
    root: &Path,
    archive_root: &Path,
    artifacts: &[(PathBuf, PathBuf)],
) -> Result<Vec<PathBuf>, OutputError> {
    let absolute_archive = root.join(archive_root);
    if let Some(parent) = absolute_archive.parent() {
        std::fs::create_dir_all(parent).map_err(|source| OutputError::CreateDir {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    std::fs::create_dir(&absolute_archive).map_err(|source| OutputError::CreateDir {
        path: absolute_archive,
        source,
    })?;
    let mut archived_artifacts = Vec::new();
    for (artifact, relative_artifact) in artifacts {
        let archive_path = archive_root.join(relative_artifact);
        copy_relative_file(root, artifact, &archive_path)?;
        archived_artifacts.push(archive_path);
    }
    Ok(archived_artifacts)
}

fn copy_relative_file(root: &Path, from: &Path, to: &Path) -> Result<(), OutputError> {
    let absolute_from = root.join(from);
    let absolute_to = root.join(to);
    if let Some(parent) = absolute_to.parent() {
        std::fs::create_dir_all(parent).map_err(|source| OutputError::CreateDir {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    std::fs::copy(&absolute_from, &absolute_to).map_err(|source| OutputError::CopyFile {
        from: absolute_from,
        to: absolute_to,
        source,
    })?;
    Ok(())
}
