use std::path::{Path, PathBuf};

use crate::messages::MANIFEST_ARCHIVE_ROOT;
use crate::reporting::output::ARCHIVE_ROOT_RELATIVE_PATH;

pub(super) fn latest_archive_root(
    root: &Path,
    report_id: &str,
) -> Result<Option<PathBuf>, crate::ReportsError> {
    let archive_root = root.join(ARCHIVE_ROOT_RELATIVE_PATH);
    let entries = match std::fs::read_dir(&archive_root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(crate::error::config(
                sc_error::fill(MANIFEST_ARCHIVE_ROOT, &[&archive_root.display()]),
                source,
            ));
        }
    };
    let mut candidates = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| {
            crate::error::config(
                sc_error::fill(MANIFEST_ARCHIVE_ROOT, &[&archive_root.display()]),
                source,
            )
        })?;
        let report_root = entry.path().join(report_id);
        match std::fs::metadata(&report_root) {
            Ok(metadata) if metadata.is_dir() => candidates.push(
                PathBuf::from(ARCHIVE_ROOT_RELATIVE_PATH)
                    .join(entry.file_name())
                    .join(report_id),
            ),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(crate::error::config(
                    sc_error::fill(MANIFEST_ARCHIVE_ROOT, &[&report_root.display()]),
                    source,
                ));
            }
        }
    }
    Ok(candidates.into_iter().max())
}

#[cfg(all(test, unix))]
mod tests {
    use crate::fs_fixture::temp_root;

    #[test]
    fn archive_root_file_reports_read_error() {
        let root = temp_root("archive-root-file");
        std::fs::create_dir(root.join("reports")).unwrap();
        std::fs::write(root.join("reports/archive"), "file").unwrap();
        let error = super::latest_archive_root(&root, "test").unwrap_err();
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        assert_eq!(error.class(), sc_composer::codes::CONFIG);
        assert_eq!(
            error.to_string(),
            format!(
                "failed to inspect archive root {}",
                root.join("reports/archive").display()
            )
        );
        assert!(
            std::error::Error::source(&error)
                .unwrap()
                .is::<std::io::Error>()
        );
    }
}
