//! Layered configuration for sc-compose deliverables.

pub mod codes;
mod load;

pub use load::load;

use std::collections::BTreeMap;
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
    ///
    /// # Errors
    /// Returns an I/O error when the current directory cannot be read.
    pub fn from_process(workspace_root: PathBuf) -> std::io::Result<Self> {
        let current_dir = std::env::current_dir()?;
        let environment = std::env::vars_os().collect::<Vec<_>>();
        let home = env_path(
            &environment,
            if cfg!(windows) { "USERPROFILE" } else { "HOME" },
        );
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(std::path::Path::to_path_buf));
        Ok(Self {
            workspace_root,
            workspace_display_root: None,
            current_dir,
            home,
            exe_dir,
            environment,
        })
    }
}

/// Load configuration for a workspace path using the process environment.
///
/// # Errors
/// Returns an I/O error if the workspace or current directory cannot be resolved.
pub fn load_from(start: &Path) -> Result<Settings, sc_error::Error> {
    let canonical = start
        .canonicalize()
        .map_err(|source| sc_error::Error::io(start, source))?;
    let mut context = LoadContext::from_process(canonical)
        .map_err(|source| sc_error::Error::io(Path::new("."), source))?;
    context.workspace_display_root = Some(context.current_dir.join(start));
    Ok(load(&context))
}

/// Load configuration after verifying the requested workspace is a directory.
///
/// # Errors
/// Returns `ERR_IO` with `path` and the native cause when metadata cannot be read,
/// when `path` is not a directory, or when configuration loading cannot resolve it.
pub fn load_workspace_from(path: &Path) -> Result<Settings, sc_error::Error> {
    if std::fs::metadata(path)
        .map_err(|source| sc_error::Error::io(path, source))?
        .is_dir()
    {
        load_from(path)
    } else {
        Err(sc_error::Error::io(
            path,
            std::io::Error::new(
                std::io::ErrorKind::NotADirectory,
                "working directory is not a directory",
            ),
        ))
    }
}

fn env_path(environment: &[(OsString, OsString)], name: &str) -> Option<PathBuf> {
    environment
        .iter()
        .find(|(key, _)| {
            key == name
                || (cfg!(windows)
                    && key
                        .to_str()
                        .is_some_and(|key| key.eq_ignore_ascii_case(name)))
        })
        .map(|(_, value)| PathBuf::from(value))
}

pub(crate) fn default_log_root(current_dir: &Path) -> PathBuf {
    current_dir.join(".sc-compose")
}

pub(crate) fn usable_path(path: &Path) -> bool {
    !path.as_os_str().is_empty() && path.as_os_str().to_str().is_some()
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

impl AllowedRoot {
    /// Project the public root fields used by language adapters.
    #[must_use]
    pub fn fields(&self) -> BTreeMap<String, String> {
        BTreeMap::from([
            ("name".to_owned(), self.name.clone()),
            ("path".to_owned(), self.display_path.display().to_string()),
            ("source".to_owned(), self.source.to_string()),
        ])
    }
}

/// A named root excluded from the effective configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedRoot {
    /// Configured root name.
    pub name: String,
    /// The original warning text explaining the exclusion.
    pub reason: String,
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
    /// An allowed-roots entry has an invalid value.
    InvalidRoot {
        name: String,
        source: SettingSource,
        message: String,
    },
    /// A value is invalid.
    InvalidValue {
        key: String,
        source: SettingSource,
        message: String,
    },
}

impl ConfigWarning {
    /// Format the stable code and warning text for human output.
    #[must_use]
    pub fn coded_message(&self) -> String {
        format!("{}: {self}", self.code().wire())
    }

    /// Project the public warning fields used by language adapters.
    #[must_use]
    pub fn fields(&self) -> BTreeMap<String, String> {
        BTreeMap::from([
            ("code".to_owned(), self.code().wire().to_owned()),
            ("message".to_owned(), self.to_string()),
        ])
    }

    /// Stable diagnostic code.
    #[must_use]
    pub const fn code(&self) -> sc_error::Code {
        match self {
            Self::FileUnparsable { .. } => codes::WARN_CONFIG_FILE_UNPARSABLE,
            Self::FileUnreadable { .. } => codes::WARN_CONFIG_FILE_UNREADABLE,
            Self::UnknownKey { .. } => codes::WARN_CONFIG_UNKNOWN_KEY,
            Self::RootMissing { .. } => codes::WARN_CONFIG_ROOT_MISSING,
            Self::RootNotFolder { .. } => codes::WARN_CONFIG_ROOT_NOT_FOLDER,
            Self::InvalidValue { .. } | Self::InvalidRoot { .. } => {
                codes::WARN_CONFIG_INVALID_VALUE
            }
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
            Self::InvalidRoot {
                name,
                source,
                message,
            } => {
                write!(f, "invalid allowed_roots.{name} ({source}): {message}")
            }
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
    pub templates_dir: Option<PathBuf>,
    /// Bundled data directory, if discoverable.
    pub data_dir: Option<PathBuf>,
    /// Log directory.
    pub log_root: PathBuf,
    /// Optional executable override.
    pub bd_executable: Option<PathBuf>,
    /// Nonfatal configuration problems.
    pub warnings: Vec<ConfigWarning>,
}

impl Settings {
    /// List excluded roots without formatting the effective root report.
    #[must_use]
    pub fn skipped_roots(&self) -> Vec<SkippedRoot> {
        self.warnings
            .iter()
            .filter_map(|warning| {
                let name = match warning {
                    ConfigWarning::RootMissing { name, .. }
                    | ConfigWarning::RootNotFolder { name, .. }
                    | ConfigWarning::InvalidRoot { name, .. } => name.as_str(),
                    ConfigWarning::InvalidValue { key, .. } => {
                        key.strip_prefix("allowed_roots.")?
                    }
                    _ => return None,
                };
                Some(SkippedRoot {
                    name: name.to_owned(),
                    reason: warning.to_string(),
                })
            })
            .collect()
    }

    /// Return the paths of the effective allowed roots.
    #[must_use]
    pub fn allowed_root_paths(&self) -> Vec<PathBuf> {
        self.allowed_roots
            .iter()
            .map(|root| root.path.clone())
            .collect()
    }

    /// Fileless settings, with the log root from a nonempty environment override or the current directory.
    #[must_use]
    pub fn builtin(current_dir: &Path, environment: &[(OsString, OsString)]) -> Self {
        let log_root = env_path(environment, LOG_ROOT_ENV)
            .filter(|path| usable_path(path))
            .unwrap_or_else(|| default_log_root(current_dir));
        Self {
            allowed_roots: Vec::new(),
            templates_dir: None,
            data_dir: None,
            log_root,
            bd_executable: None,
            warnings: Vec::new(),
        }
    }

    /// Return the bundled examples directory, if the data directory is known.
    #[must_use]
    pub fn examples_dir(&self) -> Option<PathBuf> {
        self.data_dir.as_ref().map(|path| path.join("examples"))
    }
}

#[cfg(test)]
mod projection_tests {
    use super::*;

    #[test]
    fn warning_fields_and_coded_message_keep_exact_contract() {
        let warning = ConfigWarning::UnknownKey {
            key: "unsupported".to_owned(),
            source: SettingSource::Env("SC_COMPOSE__UNSUPPORTED".to_owned()),
        };
        assert_eq!(
            warning.coded_message(),
            "WARN_CONFIG_UNKNOWN_KEY: unknown key unsupported (env:SC_COMPOSE__UNSUPPORTED)"
        );
        assert_eq!(
            warning.fields(),
            BTreeMap::from([
                ("code".to_owned(), "WARN_CONFIG_UNKNOWN_KEY".to_owned()),
                (
                    "message".to_owned(),
                    "unknown key unsupported (env:SC_COMPOSE__UNSUPPORTED)".to_owned()
                ),
            ])
        );
    }

    #[test]
    fn root_fields_use_display_path_and_source() {
        let root = AllowedRoot {
            name: "shared".to_owned(),
            path: PathBuf::from("canonical"),
            display_path: PathBuf::from("display"),
            source: SettingSource::BuiltIn,
        };
        assert_eq!(
            root.fields(),
            BTreeMap::from([
                ("name".to_owned(), "shared".to_owned()),
                ("path".to_owned(), "display".to_owned()),
                ("source".to_owned(), "built_in".to_owned()),
            ])
        );
    }
}

#[cfg(test)]
mod builtin_tests {
    use super::*;

    #[test]
    fn builtin_uses_only_nonempty_log_override() {
        let cwd = Path::new("work");
        for (environment, expected) in [
            (vec![], cwd.join(".sc-compose")),
            (
                vec![(LOG_ROOT_ENV.into(), "override".into())],
                PathBuf::from("override"),
            ),
            (
                vec![(LOG_ROOT_ENV.into(), "".into())],
                cwd.join(".sc-compose"),
            ),
        ] {
            let settings = Settings::builtin(cwd, &environment);
            assert_eq!(settings.log_root, expected);
            assert!(settings.allowed_roots.is_empty());
            assert!(settings.templates_dir.is_none() && settings.data_dir.is_none());
            assert!(settings.bd_executable.is_none() && settings.warnings.is_empty());
        }
        #[cfg(windows)]
        assert_eq!(
            Settings::builtin(cwd, &[("sc_log_root".into(), "override".into())]).log_root,
            PathBuf::from("override")
        );
    }
}
