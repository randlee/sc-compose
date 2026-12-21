use std::path::{Path, PathBuf};

use crate::ReportsError;
use crate::path_utils::create_parent;

pub(super) fn archive_artifacts(
    root: &Path,
    archive_root: &Path,
    artifacts: &[(PathBuf, PathBuf)],
) -> Result<Vec<PathBuf>, ReportsError> {
    let absolute_archive = root.join(archive_root);
    create_parent(&absolute_archive)?;
    std::fs::create_dir(&absolute_archive)
        .map_err(|source| crate::error::write(&absolute_archive, source))?;
    let mut archived_artifacts = Vec::new();
    for (artifact, relative_artifact) in artifacts {
        let archive_path = archive_root.join(relative_artifact);
        copy_relative_file(root, artifact, &archive_path)?;
        archived_artifacts.push(archive_path);
    }
    Ok(archived_artifacts)
}

fn copy_relative_file(root: &Path, from: &Path, to: &Path) -> Result<(), ReportsError> {
    let absolute_from = root.join(from);
    let absolute_to = root.join(to);
    create_parent(&absolute_to)?;
    std::fs::copy(&absolute_from, &absolute_to).map_err(|source| {
        crate::error::render_write(
            &absolute_to,
            sc_error::fill(
                crate::messages::REPORT_COPY_ARTIFACT,
                &[&absolute_from.display(), &absolute_to.display()],
            ),
            source,
        )
    })?;
    Ok(())
}
