//! Layered configuration for sc-compose deliverables.

mod files;
mod load;

pub use load::load;

use std::ffi::OsString;
use std::path::PathBuf;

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
    /// Process current directory for defaults independent of the workspace root.
    pub current_dir: PathBuf,
    /// Home directory, if available.
    pub home: Option<PathBuf>,
    /// Executable directory, if available.
    pub exe_dir: Option<PathBuf>,
    /// Snapshot of process environment variables.
    pub environment: Vec<(OsString, OsString)>,
}

impl LoadContext {
    /// Capture process inputs for an already-canonical workspace root.
    #[must_use]
    pub fn from_process(workspace_root: PathBuf) -> Self {
        let environment = std::env::vars_os().collect::<Vec<_>>();
        let home = environment
            .iter()
            .find(|(key, _)| key == if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|(_, value)| PathBuf::from(value));
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(std::path::Path::to_path_buf));
        let current_dir = std::env::current_dir().unwrap_or_else(|_| workspace_root.clone());
        Self {
            workspace_root,
            current_dir,
            home,
            exe_dir,
            environment,
        }
    }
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
