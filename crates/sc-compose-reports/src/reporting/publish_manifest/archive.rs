use std::path::{Path, PathBuf};

use crate::reporting::output::ARCHIVE_ROOT_RELATIVE_PATH;

use super::error::PublishManifestError;

pub(super) fn latest_archive_root(
    root: &Path,
    report_id: &str,
) -> Result<Option<PathBuf>, PublishManifestError> {
    let archive_root = root.join(ARCHIVE_ROOT_RELATIVE_PATH);
    let entries = match std::fs::read_dir(&archive_root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(PublishManifestError::ReadArchiveRoot {
                path: archive_root,
                source,
            });
        }
    };
    let mut candidates = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| PublishManifestError::ReadArchiveRoot {
            path: archive_root.clone(),
            source,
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
                return Err(PublishManifestError::ReadArchiveRoot {
                    path: report_root,
                    source,
                });
            }
        }
    }
    candidates.sort();
    Ok(candidates.pop())
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn archive_root_file_reports_read_error() {
        let mut sequence = 0_u64;
        let root = loop {
            let path = std::env::temp_dir().join(format!(
                "sc-compose-archive-test-{}-{sequence}",
                std::process::id()
            ));
            match std::fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => sequence += 1,
                Err(error) => panic!("create archive test root: {error}"),
            }
        };
        std::fs::create_dir(root.join("reports")).unwrap();
        std::fs::write(root.join("reports/archive"), "file").unwrap();
        assert!(matches!(
            super::latest_archive_root(&root, "test"),
            Err(super::PublishManifestError::ReadArchiveRoot { .. })
        ));
        std::fs::remove_dir_all(root).unwrap();
    }
}
