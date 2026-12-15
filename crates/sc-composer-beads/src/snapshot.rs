//! Request-owned input files kept alive while bd consumes them.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{BeadComposeError, messages};
use crate::paths::public_path_buf;

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Generate a process-unique name with a timestamp to avoid stale PID reuse.
pub(crate) fn unique_name(prefix: &str, suffix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}{}-{nanos}-{sequence}{suffix}", std::process::id())
}

/// Create and sync a new file, removing an incomplete file on write failure.
pub(crate) fn write_new_synced(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let result = file.write_all(contents).and_then(|()| file.sync_all());
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}

pub(crate) struct InputSnapshot {
    path: PathBuf,
}

impl InputSnapshot {
    fn snapshot_path(destination: &Path) -> Result<PathBuf, BeadComposeError> {
        // bd chooses TOML only for the complete .formula.toml suffix.
        let name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let suffix = crate::formula::output_suffix(Path::new(name)).map_or_else(
            || {
                destination
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .unwrap_or("json")
            },
            |format| format.output.trim_start_matches('.'),
        );
        sibling_unique(destination, ".sc-compose-input-", &format!(".{suffix}"))
    }

    pub(crate) fn reserve(destination: &Path) -> Result<Self, BeadComposeError> {
        let path = Self::snapshot_path(destination)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(render_error)?;
        Ok(Self { path })
    }

    pub(crate) fn write(destination: &Path, contents: &[u8]) -> Result<Self, BeadComposeError> {
        let path = Self::snapshot_path(destination)?;
        write_new_synced(&path, contents).map_err(render_error)?;
        Ok(Self { path })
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
        crate::render::atomic_write(destination, &contents)
            .map_err(|error| output_error(destination, error))
    }
}

impl Drop for InputSnapshot {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub(crate) fn render_error(
    error: impl std::error::Error + Send + Sync + 'static,
) -> BeadComposeError {
    BeadComposeError::RenderFailed {
        message: "formula input preparation failed".into(),
        source: Some(Box::new(error)),
    }
}

pub(crate) fn sibling_unique(
    path: &Path,
    prefix: &str,
    suffix: &str,
) -> Result<PathBuf, BeadComposeError> {
    let parent = path
        .parent()
        .ok_or_else(|| BeadComposeError::TemplatePathInvalid {
            path: public_path_buf(path),
            source: None,
        })?;
    if path.file_name().is_none() {
        return Err(BeadComposeError::TemplatePathInvalid {
            path: public_path_buf(path),
            source: None,
        });
    }
    Ok(parent.join(unique_name(prefix, suffix)))
}

pub(crate) fn output_error(destination: &Path, error: BeadComposeError) -> BeadComposeError {
    match error {
        BeadComposeError::RenderFailed { message, source } => {
            let cause = source.map_or(message, |source| source.to_string());
            BeadComposeError::OutputPathInvalid {
                path: public_path_buf(destination),
                rule: sc_composer::msg!(messages::PUBLISH_OUTPUT, cause),
            }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    fn error_chain(error: &(dyn Error + 'static)) -> String {
        let mut messages = Vec::new();
        let mut current = Some(error);
        while let Some(error) = current {
            messages.push(error.to_string());
            current = error.source();
        }
        messages.join(": ")
    }

    #[test]
    fn render_error_retains_io_source() {
        let error = super::render_error(std::io::Error::other("controlled snapshot failure"));
        assert!(Error::source(&error).is_some());
        assert_eq!(
            error_chain(&error)
                .matches("controlled snapshot failure")
                .count(),
            1
        );
    }

    #[test]
    fn output_error_keeps_render_source_text_once() {
        let error = super::output_error(
            std::path::Path::new("out.formula.json"),
            super::render_error(std::io::Error::other("controlled snapshot failure")),
        );
        assert_eq!(
            error
                .to_string()
                .matches("controlled snapshot failure")
                .count(),
            1
        );
    }
}
