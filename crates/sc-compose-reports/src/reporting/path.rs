use crate::messages::{FAILED_TO_CANONICALIZE_2, FAILED_TO_RESOLVE};
use std::path::{Path, PathBuf};

use crate::error::ErrorDetail;

use crate::ReportsError;

pub fn canonicalize_root(root: &Path) -> Result<PathBuf, ReportsError> {
    std::fs::canonicalize(root).map_err(|error| {
        ReportsError::config(ErrorDetail::new(error).context(sc_composer::fill(
            FAILED_TO_CANONICALIZE_2,
            &[&root.display()],
        )))
    })
}

pub fn resolve_relative_path(workspace_root: &Path, path: &Path) -> Result<PathBuf, ReportsError> {
    let joined = workspace_root.join(path);
    std::fs::canonicalize(&joined).map_err(|error| {
        ReportsError::config(
            ErrorDetail::new(error)
                .context(sc_composer::fill(FAILED_TO_RESOLVE, &[&joined.display()])),
        )
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::resolve_relative_path;

    #[test]
    fn resolve_relative_path_handles_relative_inputs() {
        let root = temp_root("relative");
        let file = root.join("reports").join("smoke").join("sample.txt");
        fs::create_dir_all(file.parent().expect("sample parent")).expect("create dirs");
        fs::write(&file, "ok").expect("write sample");

        let resolved =
            resolve_relative_path(&root, PathBuf::from("reports/smoke/sample.txt").as_path())
                .expect("resolve relative path");

        assert_eq!(resolved, fs::canonicalize(file).expect("canonicalize file"));
    }

    #[test]
    fn resolve_relative_path_preserves_absolute_inputs() {
        let root = temp_root("absolute");
        let file = root.join("sample.txt");
        fs::write(&file, "ok").expect("write sample");
        let absolute = fs::canonicalize(&file).expect("canonicalize sample");

        let resolved = resolve_relative_path(&root, &absolute).expect("resolve absolute path");

        assert_eq!(resolved, absolute);
    }

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sc-compose-reporting-path-{label}-{nanos}"));
        fs::create_dir_all(&root).expect("create temp root");
        root
    }
}
