//! Request-owned input files kept alive while bd consumes them.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::BeadComposeError;
use crate::paths::public_path_buf;

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
static PUBLICATION: Mutex<()> = Mutex::new(());

#[cfg(test)]
std::thread_local! {
    static BEFORE_PUBLISH: std::cell::RefCell<Option<Box<dyn FnMut()>>> = const { std::cell::RefCell::new(None) };
}

fn with_publication<T>(
    operation: impl FnOnce() -> Result<T, BeadComposeError>,
) -> Result<T, BeadComposeError> {
    let _guard = PUBLICATION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    operation()
}

pub(crate) struct InputSnapshot {
    path: PathBuf,
}

impl InputSnapshot {
    pub(crate) fn write(destination: &Path, contents: &[u8]) -> Result<Self, BeadComposeError> {
        let parent = destination.parent().unwrap_or_else(|| Path::new("."));
        // bd chooses TOML only for the complete .formula.toml suffix.
        let name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let suffix = if name.ends_with(".formula.toml") {
            "formula.toml"
        } else if name.ends_with(".formula.json") {
            "formula.json"
        } else {
            destination
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("json")
        };
        loop {
            let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(
                ".sc-compose-input-{}-{sequence}.{suffix}",
                std::process::id()
            ));
            let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(render_error(error)),
            };
            let snapshot = Self { path };
            let result = file.write_all(contents).and_then(|()| file.sync_all());
            drop(file);
            result.map_err(render_error)?;
            return Ok(snapshot);
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn read(&self) -> Result<Vec<u8>, BeadComposeError> {
        fs::read(&self.path).map_err(render_error)
    }

    /// Publish complete bytes without relinquishing the request-owned bd input.
    pub(crate) fn publish_copy(&self, destination: &Path) -> Result<(), BeadComposeError> {
        let contents = self
            .read()
            .map_err(|error| output_error(destination, error))?;
        Self::publish_bytes(destination, &contents)
            .map_err(|error| output_error(destination, error))
    }

    pub(crate) fn publish_bytes(
        destination: &Path,
        contents: &[u8],
    ) -> Result<(), BeadComposeError> {
        validate_output_destination(destination)?;
        Self::write(destination, contents)?.persist(destination)
    }

    pub(crate) fn persist(mut self, destination: &Path) -> Result<(), BeadComposeError> {
        replace_output(&self.path, destination)?;
        self.path.clear();
        Ok(())
    }
}

impl Drop for InputSnapshot {
    fn drop(&mut self) {
        if !self.path.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn render_error(error: impl std::fmt::Display) -> BeadComposeError {
    BeadComposeError::RenderFailed {
        message: error.to_string(),
    }
}

pub(crate) fn output_error(destination: &Path, error: BeadComposeError) -> BeadComposeError {
    match error {
        BeadComposeError::RenderFailed { message } => BeadComposeError::OutputPathInvalid {
            path: public_path_buf(destination),
            rule: format!("cannot publish output: {message}"),
        },
        other => other,
    }
}

/// Reject a final output component that would redirect a renderer write.
///
/// The caller must invoke this after normalizing the output parent directory.
/// The subsequent write uses a fresh sibling temporary file and rename, so it
/// never follows the final path component.
pub(crate) fn validate_output_destination(path: &Path) -> Result<(), BeadComposeError> {
    with_publication(|| inspect_output_destination(path))
}

fn inspect_output_destination(path: &Path) -> Result<(), BeadComposeError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(BeadComposeError::OutputPathSymlink {
                path: public_path_buf(path),
            })
        }
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(BeadComposeError::OutputPathInvalid {
            path: public_path_buf(path),
            rule: "destination must be a regular file or a nonexistent path".into(),
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(BeadComposeError::OutputPathInvalid {
            path: public_path_buf(path),
            rule: format!("cannot inspect output destination: {error}"),
        }),
    }
}

pub(crate) fn replace_output(temporary: &Path, path: &Path) -> Result<(), BeadComposeError> {
    #[cfg(test)]
    BEFORE_PUBLISH.with(|hook| {
        if let Some(hook) = hook.borrow_mut().as_mut() {
            hook();
        }
    });
    // Inspect and replace under the same lock: an in-process publisher cannot
    // leave a Windows delete-pending handle racing the next inspection/rename.
    // rename replaces the destination atomically without first unlinking it.
    with_publication(|| {
        inspect_output_destination(path)?;
        fs::rename(temporary, path).map_err(render_error)
    })
}

#[cfg(test)]
mod publication_tests;

#[cfg(test)]
mod tests {
    use super::InputSnapshot;
    use std::fs;

    #[test]
    fn snapshots_preserve_private_inputs_and_clean_up_on_drop_or_failed_persist() {
        let directory = tempfile::tempdir().expect("isolated directory");
        let destination = directory.path().join("result.formula.toml");
        let first = InputSnapshot::write(&destination, b"first").unwrap();
        let second = InputSnapshot::write(&destination, b"second").unwrap();
        let first_path = first.path().to_path_buf();
        let second_path = second.path().to_path_buf();
        assert_ne!(first_path, second_path);
        assert!(first_path.to_string_lossy().ends_with(".formula.toml"));
        assert_eq!(first.read().unwrap(), b"first");
        second.publish_copy(&destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"second");
        assert_eq!(second.read().unwrap(), b"second");
        drop(first);
        assert!(!first_path.exists());
        let blocked = directory.path().join("blocked");
        fs::create_dir(&blocked).unwrap();
        second
            .persist(&blocked)
            .expect_err("cannot replace a directory with a file");
        assert!(!second_path.exists());
        assert!(blocked.is_dir());
        assert_eq!(fs::read(&destination).unwrap(), b"second");
    }
}
