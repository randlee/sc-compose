//! Owned filesystem fixtures shared by test modules through `#[path]`.

use std::ffi::OsStr;
use std::ops::Deref;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub struct TempRoot(tempfile::TempDir);

impl Deref for TempRoot {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        self.0.path()
    }
}

impl AsRef<Path> for TempRoot {
    fn as_ref(&self) -> &Path {
        self
    }
}

impl AsRef<OsStr> for TempRoot {
    fn as_ref(&self) -> &OsStr {
        self.as_os_str()
    }
}

/// Creates an owned temporary root for filesystem tests.
///
/// # Panics
///
/// Panics if the operating system cannot create the temporary directory.
pub fn temp_root(label: &str) -> TempRoot {
    let sequence = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
    TempRoot(
        tempfile::Builder::new()
            .prefix(&format!(
                "sc-test-{label}-{}-{sequence}-",
                std::process::id()
            ))
            .tempdir()
            .expect("create test directory"),
    )
}

pub fn write_file(path: &Path, contents: &str) {
    write_bytes(path, contents.as_bytes());
}

pub fn write_bytes(path: &Path, contents: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create fixture parent");
    }
    std::fs::write(path, contents).expect("write fixture");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_roots_are_distinct_and_removed_on_drop() {
        let path = {
            let first = temp_root("owned");
            let second = temp_root("owned");
            assert_ne!(first.as_os_str(), second.as_os_str());
            write_bytes(&first.join("nested/bytes"), b"first\r\nsecond\n");
            assert_eq!(
                std::fs::read(first.join("nested/bytes")).unwrap(),
                b"first\r\nsecond\n"
            );
            write_file(&second.join("text"), "fixture");
            assert_eq!(
                std::fs::read_to_string(second.join("text")).unwrap(),
                "fixture"
            );
            first.to_path_buf()
        };
        assert!(!path.exists());
    }
}
