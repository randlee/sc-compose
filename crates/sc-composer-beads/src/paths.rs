//! User-visible path display.
//!
//! Canonicalized Windows paths carry a verbatim (`\\?\`) prefix that must
//! never reach receipts, errors or `bd` arguments; every displayed path goes
//! through [`public_path_display`].

use std::path::{Path, PathBuf};

/// The spelling the engine's public path display gives a canonical Windows
/// path: `\\?\C:\x` becomes `C:\x` and `\\?\UNC\server\share\x` becomes
/// `\\server\share\x`; every other spelling is unchanged.
#[cfg(any(windows, test))]
pub(crate) fn without_verbatim_prefix(text: &str) -> std::borrow::Cow<'_, str> {
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return std::borrow::Cow::Owned(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest)
            if rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                && rest.as_bytes().get(1) == Some(&b':') =>
        {
            std::borrow::Cow::Borrowed(rest)
        }
        _ => std::borrow::Cow::Borrowed(text),
    }
}

#[cfg(windows)]
pub(crate) fn public_path_display(path: &Path) -> String {
    without_verbatim_prefix(&path.to_string_lossy()).into_owned()
}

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
            // Commands may expose a canonical Windows path with its verbatim
            // prefix. Match that exact spelling before replacing it with the
            // public source path, which is normalized separately.
            private: private.to_string_lossy().into_owned(),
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

#[cfg(all(not(windows), not(test)))]
pub(crate) fn public_path_display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Test seam: non-Windows canonical paths never carry a verbatim prefix, so a
/// test can install a marker that `public_path_display` prepends. Any error
/// path that bypasses `public_path_display` then lacks the marker.
#[cfg(all(not(windows), test))]
pub(crate) fn public_path_display(path: &Path) -> String {
    let displayed = path.to_string_lossy().into_owned();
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

    #[cfg(windows)]
    #[test]
    fn public_path_display_strips_windows_verbatim_prefix() {
        assert_eq!(
            public_path_display(Path::new(r"\\?\C:\Users\test\sample.formula.toml")),
            r"C:\Users\test\sample.formula.toml"
        );
    }

    #[cfg(windows)]
    #[test]
    fn public_path_display_converts_verbatim_unc_to_unc() {
        let separator = std::path::MAIN_SEPARATOR;
        let path = format!(
            "{separator}{separator}?{separator}UNC{separator}server{separator}share{separator}f"
        );
        assert_eq!(
            public_path_display(Path::new(&path)),
            format!("{separator}{separator}server{separator}share{separator}f")
        );
    }

    #[test]
    fn public_path_display_preserves_non_verbatim_paths() {
        assert_eq!(
            public_path_display(Path::new("plain.formula.toml")),
            "plain.formula.toml"
        );
    }

    #[test]
    fn presented_paths_replace_raw_verbatim_private_spelling() {
        let private = Path::new(r"\\?\UNC\server\share\snapshot.json");
        let public = Path::new(r"\\server\share\source.json");
        let presented = Presented::paths(private, public);
        let output = crate::ProcessOutput {
            exit_status: Some(1),
            stdout: String::new(),
            stderr: format!("failed to read {}", private.display()),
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
