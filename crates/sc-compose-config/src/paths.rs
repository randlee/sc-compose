//! Path resolution for configuration sources.

use std::path::{Path, PathBuf};

use sc_config::{ResolvedRow, Source, SourceKind};

use crate::Environment;

pub(crate) fn project(start: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let start = start.canonicalize().ok()?;
    let home = home.and_then(|path| path.canonicalize().ok());
    start.ancestors().find_map(|path| {
        (Some(path) != home.as_deref() && path.join(".sc").is_dir()).then(|| path.to_path_buf())
    })
}

pub(crate) fn resolve(value: &str, source: &Source, env: &Environment) -> Result<PathBuf, String> {
    if value.is_empty() {
        return Err("empty path".into());
    }
    let value = Path::new(value);
    let expanded = if let Ok(rest) = value.strip_prefix("~") {
        let home = env.home.as_ref().ok_or("home directory is unavailable")?;
        home.join(rest)
    } else {
        value.to_path_buf()
    };
    if expanded.is_absolute() {
        return Ok(expanded);
    }
    let base = match source.kind {
        SourceKind::File => {
            let path = Path::new(&source.name);
            let parent = path.parent().ok_or("configuration file has no parent")?;
            if parent
                .file_name()
                .is_some_and(|name| name == "sc-compose.d")
            {
                env.home.clone().ok_or("home directory is unavailable")?
            } else {
                parent
                    .parent()
                    .ok_or("configuration directory has no parent")?
                    .to_path_buf()
            }
        }
        SourceKind::Default => env.current_dir.clone(),
        _ => return Err("environment path must be absolute or begin with ~".into()),
    };
    Ok(base.join(expanded))
}

pub(crate) fn directory(path: &Path) -> Result<PathBuf, String> {
    let canonical = path.canonicalize().map_err(|error| error.to_string())?;
    if canonical.is_dir() {
        Ok(canonical)
    } else {
        Err("path is not a directory".into())
    }
}

pub(crate) fn directory_of(row: &ResolvedRow, env: &Environment) -> Result<PathBuf, String> {
    let value = row
        .value
        .as_str()
        .ok_or_else(|| "expected a path string".to_owned())?;
    let path = resolve(value, &row.source, env)?;
    directory(&path)
}
