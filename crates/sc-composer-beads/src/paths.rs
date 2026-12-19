//! User-visible path display.
//!
//! Canonicalized Windows paths carry a verbatim (`\\?\`) prefix that must
//! never reach receipts, errors or `bd` arguments; every displayed path goes
//! through [`public_path_display`].

use std::path::{Path, PathBuf};

#[cfg(not(all(not(windows), test)))]
pub(crate) use sc_composer::public_path_display;

/// Owned form of [`public_path_display`] for storing in user-visible errors.
pub(crate) fn public_path_buf(path: &Path) -> PathBuf {
    PathBuf::from(public_path_display(path))
}

/// Rewrites a private snapshot path to the corresponding user-visible path.
pub(crate) struct Presented {
    private: String,
    public: String,
}

impl Presented {
    pub(crate) fn paths(private: &Path, public: &Path) -> Self {
        Self {
            // Match the exact public spelling passed in command argv before
            // replacing the private snapshot with its public source path.
            private: public_path_display(private),
            public: public_path_display(public),
        }
    }

    pub(crate) fn text(&self, text: &str) -> String {
        text.replace(&self.private, &self.public)
    }

    pub(crate) fn output(&self, output: &crate::ProcessOutput) -> crate::ProcessOutput {
        output.presented(&self.private, &self.public)
    }
}

/// Test seam: non-Windows canonical paths never carry a verbatim prefix, so a
/// test can install a marker that `public_path_display` prepends. Any error
/// path that bypasses `public_path_display` then lacks the marker.
#[cfg(all(not(windows), test))]
pub(crate) fn public_path_display(path: &Path) -> String {
    let displayed = sc_composer::public_path_display(path);
    PUBLIC_PATH_MARKER.with(|marker| match marker.borrow().as_deref() {
        Some(marker) => format!("{marker}{displayed}"),
        None => displayed,
    })
}

#[cfg(all(not(windows), test))]
thread_local! {
    pub(crate) static PUBLIC_PATH_MARKER: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

pub(crate) fn rewrite_stage_paths(
    stages: &mut [crate::BeadStageReceipt],
    snapshot: &str,
    source: &str,
) {
    for stage in stages {
        for argument in &mut stage.argv {
            if argument == snapshot {
                source.clone_into(argument);
            }
        }
        stage.stderr_excerpt = stage.stderr_excerpt.replace(snapshot, source);
        stage.stdout_excerpt = stage.stdout_excerpt.replace(snapshot, source);
    }
}

pub(crate) fn present_snapshot_paths(
    stages: &mut [crate::BeadStageReceipt],
    snapshot: &Path,
    source: &Path,
) {
    let snapshot = public_path_display(snapshot);
    let source = public_path_display(source);
    rewrite_stage_paths(stages, snapshot.as_ref(), source.as_ref());
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Presented, public_path_display};

    #[test]
    fn public_path_display_preserves_non_verbatim_paths() {
        assert_eq!(
            public_path_display(Path::new("plain.formula.toml")),
            "plain.formula.toml"
        );
    }

    #[test]
    fn public_path_display_is_the_composer_rule() {
        let path = Path::new("plain.formula.toml");
        assert_eq!(
            public_path_display(path),
            sc_composer::public_path_display(path)
        );
        assert_eq!(public_path_display(Path::new("/tmp/x")), "/tmp/x");
        #[cfg(windows)]
        for (input, expected) in [
            (r"\\?\d:\x", r"d:\x"),
            (r"C:\Users\a", r"C:\Users\a"),
            (r"\\server\share\x", r"\\server\share\x"),
            (r"\\?\Volume{0000}\x", r"\\?\Volume{0000}\x"),
        ] {
            assert_eq!(public_path_display(Path::new(input)), expected, "{input}");
        }
    }

    #[test]
    fn presented_paths_replace_raw_verbatim_private_spelling() {
        let private = Path::new(r"\\?\UNC\server\share\snapshot.json");
        let public = Path::new(r"\\server\share\source.json");
        let presented = Presented::paths(private, public);
        let output = crate::ProcessOutput {
            exit_status: Some(1),
            stdout: String::new(),
            stderr: format!("failed to read {}", public_path_display(private)),
            elapsed: std::time::Duration::ZERO,
        };

        let result = presented.output(&output);
        assert_eq!(
            result.stderr,
            format!("failed to read {}", public.display())
        );
        assert!(!result.stderr.contains(r"\\?\UNC\"));
    }
}
