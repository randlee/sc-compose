use std::path::{Path, PathBuf};

/// Normalize a path string to forward slashes for stable JSON and diagnostics.
#[must_use]
pub fn to_forward_slash(path: &Path) -> String {
    let path = path.to_string_lossy();
    let verbatim_prefix: String = ['\\', '\\', '?', '\\'].iter().collect();
    let path = path.strip_prefix(&verbatim_prefix).unwrap_or(&path);
    path.replace('\\', "/")
}

/// Render `path` as one shell word that is safe to paste into a printed command.
///
/// Plain paths stay bare so ordinary output is unchanged; anything else is quoted
/// (single quotes on Unix and in PowerShell on Windows; not `cmd.exe`).
pub(crate) fn shell_arg(path: &Path) -> String {
    quote_shell_arg(&path.display().to_string(), cfg!(windows))
}

/// Quote one word for POSIX `sh` or, when `powershell`, for PowerShell (not `cmd.exe`).
fn quote_shell_arg(text: &str, powershell: bool) -> String {
    let bare =
        |c: char| c.is_ascii_alphanumeric() || "_./:@+,=-".contains(c) || (powershell && c == '\\');
    // A leading `-` would read as an option; `./` keeps a relative path a path.
    let text = if text.starts_with('-') {
        format!("./{text}")
    } else {
        text.to_owned()
    };
    if !text.is_empty() && text.chars().all(bare) {
        text
    } else {
        format!(
            "'{}'",
            text.replace('\'', if powershell { "''" } else { "'\\''" })
        )
    }
}

/// Return a readable lexical path without performing filesystem I/O.
#[must_use]
pub fn public_path_display(path: &Path) -> String {
    lexical_display(path).to_string_lossy().into_owned()
}

/// Normalize paths to forward slashes, preserving their input order.
#[must_use]
pub fn to_forward_slash_all(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| to_forward_slash(path)).collect()
}

/// Plan an output path using an explicit path or the caller's profile id.
#[must_use]
pub fn derived_output_path(
    request: &crate::ComposeRequest,
    explicit: Option<&Path>,
    id: &str,
) -> PathBuf {
    if let Some(path) = explicit {
        return path.to_path_buf();
    }
    match &request.mode {
        crate::ComposeMode::File { template_path } => strip_j2_suffix(template_path),
        crate::ComposeMode::Profile { name, .. } => request
            .root
            .as_path()
            .join(".prompts")
            .join(format!("{name}-{id}.md")),
    }
}

fn strip_j2_suffix(path: &Path) -> PathBuf {
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return path.to_path_buf();
    };
    let Some(stripped) = file_name.strip_suffix(".j2") else {
        return path.to_path_buf();
    };

    let mut rebuilt = path.to_path_buf();
    rebuilt.set_file_name(stripped);
    rebuilt
}

/// Choose a readable path spelling while preserving Windows filesystem identity.
///
/// Existing Windows paths use their canonical spelling, removing a verbatim
/// prefix only when the shorter spelling resolves to the same canonical path.
/// Missing Windows paths use lexical display; other platforms are unchanged.
#[must_use]
pub fn display_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(canonical) = path.canonicalize() {
            return canonical_display_with(&canonical, Path::canonicalize);
        }
        lexical_display(path)
    }
    #[cfg(not(windows))]
    path.to_path_buf()
}

#[cfg(windows)]
fn canonical_display_with(
    path: &Path,
    canonicalize: impl FnOnce(&Path) -> std::io::Result<PathBuf>,
) -> PathBuf {
    let shortened = lexical_display(path);
    if shortened.as_path() != path && canonicalize(&shortened).ok().as_deref() == Some(path) {
        shortened
    } else {
        path.to_path_buf()
    }
}

#[cfg(not(windows))]
pub(crate) fn lexical_display(path: &Path) -> PathBuf {
    path.to_path_buf()
}

#[cfg(windows)]
pub(crate) fn lexical_display(path: &Path) -> PathBuf {
    use std::ffi::OsString;
    use std::path::{Component, Prefix};
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return path.to_path_buf();
    };
    let mut shortened = match prefix.kind() {
        Prefix::VerbatimDisk(drive) => PathBuf::from(format!("{}:\\", char::from(drive))),
        Prefix::VerbatimUNC(server, share) => {
            let mut prefix = OsString::from(r"\\");
            prefix.push(server);
            prefix.push(r"\");
            prefix.push(share);
            prefix.push(r"\");
            PathBuf::from(prefix)
        }
        _ => return path.to_path_buf(),
    };
    for component in components {
        if !matches!(component, Component::RootDir) {
            shortened.push(component.as_os_str());
        }
    }
    shortened
}

#[cfg(all(test, windows))]
mod display_tests {
    use super::*;
    use crate::fs_fixture::temp_root;

    #[test]
    fn canonical_disk_path_round_trips() {
        let temp = temp_root("display-canonical-path");
        let file = temp.join("outside.md");
        std::fs::write(&file, "outside").unwrap();
        let canonical = file.canonicalize().unwrap();
        let displayed = display_path(&canonical);
        assert!(!displayed.to_string_lossy().starts_with(r"\\?\"));
        assert_eq!(displayed.canonicalize().unwrap(), canonical);
    }

    #[test]
    fn missing_disk_path_shortens_only_the_verbatim_prefix() {
        let root = temp_root("display-missing-path");
        let canonical = root.canonicalize().unwrap();
        let missing = canonical.join("missing").join("leaf.md");
        assert!(!missing.exists());
        assert_eq!(
            display_path(&missing),
            display_path(&canonical).join("missing").join("leaf.md")
        );
        assert!(
            !display_path(&missing)
                .to_string_lossy()
                .starts_with(r"\\?\")
        );
    }

    #[test]
    fn lexical_unc_display_retains_the_missing_suffix() {
        assert_eq!(
            lexical_display(Path::new(r"\\?\UNC\server\share\missing\leaf.md")),
            Path::new(r"\\server\share\missing\leaf.md")
        );
    }

    #[test]
    fn generated_unc_path_requires_a_matching_round_trip() {
        let canonical = Path::new(r"\\?\UNC\server\share\outside.md");
        let displayed = canonical_display_with(canonical, |path| {
            assert_eq!(path, Path::new(r"\\server\share\outside.md"));
            Ok(canonical.to_path_buf())
        });
        assert_eq!(displayed, Path::new(r"\\server\share\outside.md"));
        let retained =
            canonical_display_with(canonical, |_| Err(std::io::Error::other("controlled")));
        assert_eq!(retained, canonical);
    }
}

#[cfg(test)]
mod public_display_tests {
    use super::*;

    #[test]
    fn public_path_display_leaves_other_spellings_unchanged() {
        for path in ["plain", "relative/path", ""] {
            assert_eq!(public_path_display(Path::new(path)), path);
        }
    }

    #[cfg(windows)]
    #[test]
    fn public_path_display_agrees_with_lexical_display() {
        for (input, expected) in [
            (r"\\?\C:\x", r"C:\x"),
            (r"\\?\UNC\server\share\x", r"\\server\share\x"),
        ] {
            assert_eq!(public_path_display(Path::new(input)), expected);
            assert_eq!(Path::new(expected), lexical_display(Path::new(input)));
        }
    }

    #[test]
    fn shell_arg_keeps_plain_paths_bare() {
        assert_eq!(shell_arg(Path::new("/tmp/a-b_c.md")), "/tmp/a-b_c.md");
    }

    #[cfg(unix)]
    #[test]
    fn shell_arg_single_quotes_unsafe_paths() {
        assert_eq!(shell_arg(Path::new("/t/a b.md")), "'/t/a b.md'");
        assert_eq!(
            shell_arg(Path::new("/t/x;touch P;.md")),
            "'/t/x;touch P;.md'"
        );
        assert_eq!(shell_arg(Path::new("/t/it's.md")), r"'/t/it'\''s.md'");
    }

    #[test]
    fn powershell_quoting_makes_metacharacters_one_literal_word() {
        assert_eq!(quote_shell_arg(r"C:\t\a.md", true), r"C:\t\a.md");
        assert_eq!(
            quote_shell_arg(r"C:\t\a $b`c%d'e.md", true),
            r"'C:\t\a $b`c%d''e.md'"
        );
    }

    #[test]
    fn percent_is_never_bare_and_leading_dash_gets_dot_slash() {
        assert_eq!(quote_shell_arg("/t/100%.md", false), "'/t/100%.md'");
        assert_eq!(quote_shell_arg("-x.md", false), "./-x.md");
        assert_eq!(quote_shell_arg("-x y.md", true), "'./-x y.md'");
    }
}
