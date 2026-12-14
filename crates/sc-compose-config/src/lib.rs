//! Layered configuration for sc-compose deliverables.

mod files;
mod load;

pub use load::load;

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

/// Legacy template-directory override variable.
pub const TEMPLATE_DIR_ENV: &str = "SC_COMPOSE_TEMPLATE_DIR";
/// Legacy bundled-data override variable.
pub const DATA_DIR_ENV: &str = "SC_COMPOSE_DATA_DIR";
/// Legacy log-root override variable.
pub const LOG_ROOT_ENV: &str = "SC_LOG_ROOT";

/// Explicit process inputs for configuration loading.
#[derive(Clone, Debug)]
pub struct LoadContext {
    /// Canonical workspace root.
    pub workspace_root: PathBuf,
    /// Original absolute workspace path for presentation.
    pub workspace_display_root: Option<PathBuf>,
    /// Process current directory for defaults independent of the workspace root.
    pub current_dir: Option<PathBuf>,
    /// Home directory, if available.
    pub home: Option<PathBuf>,
    /// Executable directory, if available.
    pub exe_dir: Option<PathBuf>,
    /// Snapshot of process environment variables.
    pub environment: Vec<(OsString, OsString)>,
}

impl LoadContext {
    fn current_dir_or_workspace(&self) -> &Path {
        self.current_dir.as_deref().unwrap_or(&self.workspace_root)
    }
    /// Capture process inputs for an already-canonical workspace root.
    #[must_use]
    pub fn from_process(workspace_root: PathBuf) -> Self {
        Self::from_process_with_current_dir(workspace_root, std::env::current_dir())
    }

    /// Capture process inputs with a separate lexical workspace path.
    #[must_use]
    pub fn from_process_with_display(workspace_root: PathBuf, display: PathBuf) -> Self {
        let mut context = Self::from_process(workspace_root);
        context.workspace_display_root = Some(display);
        context
    }

    fn from_process_with_current_dir(
        workspace_root: PathBuf,
        current_dir: std::io::Result<PathBuf>,
    ) -> Self {
        let environment = std::env::vars_os().collect::<Vec<_>>();
        let home = environment
            .iter()
            .find(|(key, _)| key == if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|(_, value)| PathBuf::from(value));
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(std::path::Path::to_path_buf));
        let current_dir = current_dir.ok();
        Self {
            workspace_root,
            workspace_display_root: None,
            current_dir,
            home,
            exe_dir,
            environment,
        }
    }
}

/// Load configuration for a workspace path using the process environment.
///
/// # Errors
/// Returns an I/O error if the workspace or current directory cannot be resolved.
pub fn load_from(start: &Path) -> std::io::Result<Settings> {
    load_from_with_current_dir(start, std::env::current_dir())
}

fn load_from_with_current_dir(
    start: &Path,
    current_dir: std::io::Result<PathBuf>,
) -> std::io::Result<Settings> {
    let root = start.canonicalize()?;
    let cwd = current_dir?;
    let display = if start.is_absolute() {
        start.to_path_buf()
    } else {
        cwd.join(start)
    };
    let mut context = LoadContext::from_process_with_current_dir(root, Ok(cwd));
    context.workspace_display_root = Some(display);
    Ok(load(&context))
}

/// Origin of an effective setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingSource {
    /// Built-in default.
    BuiltIn,
    /// Installer-owned drop-in.
    DropIn(PathBuf),
    /// User file.
    User(PathBuf),
    /// Project file.
    Project(PathBuf),
    /// Project-local file.
    Local(PathBuf),
    /// Environment override.
    Env(String),
}

impl fmt::Display for SettingSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BuiltIn => f.write_str("built_in"),
            Self::DropIn(path) => write!(f, "drop_in:{}", path.display()),
            Self::User(path) => write!(f, "user:{}", path.display()),
            Self::Project(path) => write!(f, "project:{}", path.display()),
            Self::Local(path) => write!(f, "local:{}", path.display()),
            Self::Env(name) => write!(f, "env:{name}"),
        }
    }
}

/// Value and the layer that supplied it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved<T> {
    /// Effective value.
    pub value: T,
    /// Origin of the value.
    pub source: SettingSource,
}

/// Named canonical directory available for confined reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllowedRoot {
    /// Root name.
    pub name: String,
    /// Canonical directory.
    pub path: PathBuf,
    /// Lexical path used in user-facing diagnostics.
    pub display_path: PathBuf,
    /// Declaring layer.
    pub source: SettingSource,
}

/// A nonfatal configuration problem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigWarning {
    /// A file could not be parsed.
    FileUnparsable {
        path: PathBuf,
        line: usize,
        column: usize,
        message: String,
    },
    /// A file could not be read.
    FileUnreadable { path: PathBuf, message: String },
    /// A key is not supported.
    UnknownKey { key: String, source: SettingSource },
    /// A root does not exist.
    RootMissing {
        name: String,
        path: PathBuf,
        source: SettingSource,
    },
    /// A root is not a directory.
    RootNotFolder {
        name: String,
        path: PathBuf,
        source: SettingSource,
    },
    /// A value is invalid.
    InvalidValue {
        key: String,
        source: SettingSource,
        message: String,
    },
}

impl ConfigWarning {
    /// Stable diagnostic code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::FileUnparsable { .. } => "WARN_CONFIG_FILE_UNPARSABLE",
            Self::FileUnreadable { .. } => "WARN_CONFIG_FILE_UNREADABLE",
            Self::UnknownKey { .. } => "WARN_CONFIG_UNKNOWN_KEY",
            Self::RootMissing { .. } => "WARN_CONFIG_ROOT_MISSING",
            Self::RootNotFolder { .. } => "WARN_CONFIG_ROOT_NOT_FOLDER",
            Self::InvalidValue { .. } => "WARN_CONFIG_INVALID_VALUE",
        }
    }
}

impl fmt::Display for ConfigWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileUnparsable {
                path,
                line,
                column,
                message,
            } => write!(f, "{}:{line}:{column}: {message}", path.display()),
            Self::FileUnreadable { path, message } => {
                write!(f, "cannot read {}: {message}", path.display())
            }
            Self::UnknownKey { key, source } => write!(f, "unknown key {key} ({source})"),
            Self::RootMissing { name, path, source } => write!(
                f,
                "root {name} does not exist: {} ({source})",
                path.display()
            ),
            Self::RootNotFolder { name, path, source } => write!(
                f,
                "root {name} is not a directory: {} ({source})",
                path.display()
            ),
            Self::InvalidValue {
                key,
                source,
                message,
            } => write!(f, "invalid {key} ({source}): {message}"),
        }
    }
}

/// Effective settings and nonfatal diagnostics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Effective named roots.
    pub allowed_roots: Vec<AllowedRoot>,
    /// Template store directory.
    pub templates_dir: Option<Resolved<PathBuf>>,
    /// Bundled data directory, if discoverable.
    pub data_dir: Option<Resolved<PathBuf>>,
    /// Log directory.
    pub log_root: Resolved<PathBuf>,
    /// Optional executable override.
    pub bd_executable: Option<Resolved<PathBuf>>,
    /// Nonfatal configuration problems.
    pub warnings: Vec<ConfigWarning>,
}

fn examples_dir(data_dir: Option<&Resolved<PathBuf>>) -> Option<PathBuf> {
    data_dir.map(|path| path.value.join("examples"))
}

impl Settings {
    /// Return the bundled examples directory, if the data directory is known.
    #[must_use]
    pub fn examples_dir(&self) -> Option<PathBuf> {
        examples_dir(self.data_dir.as_ref())
    }
}

#[cfg(test)]
mod process_tests {
    use super::*;

    #[test]
    fn unavailable_current_directory_is_reported() {
        let root = PathBuf::from("workspace");
        let mut context = LoadContext::from_process_with_current_dir(
            root.clone(),
            Err(std::io::Error::other("controlled failure")),
        );
        context.home = None;
        context.exe_dir = None;
        context.environment.clear();
        let settings = load(&context);
        assert_eq!(settings.log_root.value, root.join(".sc-compose"));
        assert!(settings.warnings.iter().any(|warning| matches!(warning, ConfigWarning::FileUnreadable { message, .. } if message.contains("current directory"))));
    }

    #[test]
    fn load_from_propagates_unavailable_current_directory() {
        let root = tempfile::tempdir().unwrap();
        let result = load_from_with_current_dir(
            root.path(),
            Err(std::io::Error::other("controlled failure")),
        );
        let error = result.expect_err("current directory failure must be returned");
        assert_eq!(error.to_string(), "controlled failure");
    }
}
