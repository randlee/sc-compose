use crate::messages::FAILED_TO_CREATE;
use std::fs;
use std::path::Path;

use crate::error::ErrorDetail;

use crate::ReportsError as CommandError;

use super::scaffold_constants::{SCAFFOLD_DIRECTORIES, SCAFFOLD_FILES};

pub fn write_report_scaffold(workspace_root: &Path) -> Result<Vec<String>, CommandError> {
    let mut created_paths = Vec::new();
    for relative_dir in SCAFFOLD_DIRECTORIES {
        ensure_dir(workspace_root, relative_dir, &mut created_paths)?;
    }
    for (path, contents) in SCAFFOLD_FILES {
        write_if_missing(workspace_root, path, contents, &mut created_paths)?;
    }
    Ok(created_paths)
}

fn ensure_dir(
    workspace_root: &Path,
    relative: &str,
    created_paths: &mut Vec<String>,
) -> Result<(), CommandError> {
    let path = workspace_root.join(relative);
    if !path.exists() {
        fs::create_dir_all(&path).map_err(|error| {
            CommandError::render_write(
                ErrorDetail::new(error)
                    .context(sc_composer::fill(FAILED_TO_CREATE, &[&path.display()])),
            )
        })?;
        created_paths.push(format!("{relative}/"));
    }
    Ok(())
}

fn write_if_missing(
    workspace_root: &Path,
    relative: &str,
    contents: &str,
    created_paths: &mut Vec<String>,
) -> Result<(), CommandError> {
    let path = workspace_root.join(relative);
    if !path.exists() {
        crate::path_utils::write_creating_parent(&path, contents.as_bytes())
            .map_err(|error| CommandError::render_write(ErrorDetail::new(error)))?;
        created_paths.push(relative.to_owned());
    }
    Ok(())
}
