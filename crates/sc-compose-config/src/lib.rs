//! Layered configuration for the sc-compose adapters.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sc_config::{Resolved, ResolvedRow};
use serde_json::json;

mod defaults;
mod layers;
mod paths;

/// Process inputs used by configuration loading.
#[derive(Clone, Debug)]
pub struct Environment {
    /// User home directory, if available.
    pub home: Option<PathBuf>,
    /// Environment variables supplied to this load.
    pub vars: Vec<(OsString, OsString)>,
    /// Directory containing the executable, if available.
    pub exe_dir: Option<PathBuf>,
    /// Current directory used for default paths.
    pub current_dir: PathBuf,
}

impl Environment {
    /// Capture the current process inputs once.
    #[must_use]
    pub fn from_process() -> Self {
        let vars: Vec<_> = std::env::vars_os().collect();
        let home = std::env::home_dir();
        Self {
            home,
            vars,
            exe_dir: std::env::current_exe()
                .ok()
                .and_then(|path| path.parent().map(Path::to_path_buf)),
            current_dir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        }
    }
}

/// Effective adapter settings and nonfatal configuration warnings.
#[derive(Clone, Debug)]
pub struct Settings {
    /// Roots that may widen read confinement.
    pub roots: EffectiveRoots,
    /// User template store directory.
    pub templates_dir: PathBuf,
    /// Bundled data directory.
    pub data_dir: PathBuf,
    /// Observability log directory.
    pub log_root: PathBuf,
    /// Optional default Beads executable.
    pub bd_executable: Option<PathBuf>,
    /// Nonfatal configuration problems.
    pub warnings: Vec<String>,
}

/// Successfully resolved roots and entries skipped while loading.
#[derive(Clone, Debug, Default)]
pub struct EffectiveRoots {
    /// Existing canonical directories.
    pub roots: Vec<AllowedRoot>,
    /// Entries that could not be used.
    pub skipped: Vec<Skipped>,
}

/// One trusted directory and its provenance.
#[derive(Clone, Debug)]
pub struct AllowedRoot {
    /// Configuration key.
    pub name: String,
    /// Canonical directory.
    pub path: PathBuf,
    /// Source of the setting.
    pub source: String,
}

/// One unusable root and its provenance.
#[derive(Clone, Debug)]
pub struct Skipped {
    /// Configuration key.
    pub name: String,
    /// Source of the setting.
    pub source: String,
    /// Why it could not be used.
    pub reason: String,
}

impl EffectiveRoots {
    /// Return the usable canonical paths.
    #[must_use]
    pub fn paths(&self) -> Vec<PathBuf> {
        self.roots.iter().map(|root| root.path.clone()).collect()
    }

    /// Describe usable and skipped roots with their provenance.
    #[must_use]
    pub fn describe(&self) -> String {
        let mut lines = Vec::new();
        for root in &self.roots {
            lines.push(format!(
                "{}: {} ({})",
                root.name,
                root.path.display(),
                root.source
            ));
        }
        for root in &self.skipped {
            lines.push(format!(
                "{}: skipped ({}) {}",
                root.name, root.source, root.reason
            ));
        }
        if lines.is_empty() {
            String::new()
        } else {
            format!("\nConfigured roots:\n{}", lines.join("\n"))
        }
    }
}

fn setting(
    rows: &[ResolvedRow],
    key: &str,
    env_var: Option<&str>,
    executable: bool,
    env: &Environment,
    warnings: &mut Vec<String>,
) -> Option<PathBuf> {
    if let Some(name) = env_var
        && let Some(value) = defaults::var(env, name)
        && (name != defaults::LOG_ROOT_ENV || !value.is_empty())
    {
        let path = PathBuf::from(value);
        let path = if path.is_absolute() || name == defaults::LOG_ROOT_ENV {
            path
        } else {
            env.current_dir.join(path)
        };
        return Some(if name == defaults::LOG_ROOT_ENV {
            path
        } else {
            path.canonicalize().unwrap_or(path)
        });
    }
    let row = rows.iter().find(|row| row.path == [key])?;
    let source = &row.source;
    let value = row
        .value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "expected a path string".to_owned());
    let result = value.and_then(|value| {
        if executable && !value.is_empty() && !value.contains(['/', '\\']) && value != "~" {
            return Ok(PathBuf::from(value));
        }
        if value.is_empty() {
            return Err("empty path".into());
        }
        let path = paths::resolve(&value, source, env)?;
        if executable {
            let path = path.canonicalize().map_err(|error| error.to_string())?;
            if !path.is_file() {
                return Err("not a file".into());
            }
            Ok(path)
        } else {
            paths::directory(&path)
        }
    });
    match result {
        Ok(path) => Some(path),
        Err(error) => {
            warnings.push(format!("{source} {key}: {error}"));
            None
        }
    }
}

fn collect_roots(
    resolved: Option<Resolved>,
    env: &Environment,
    templates: &Path,
    data: &Path,
    warnings: &mut Vec<String>,
) -> EffectiveRoots {
    let mut roots = EffectiveRoots::default();
    let Some(resolved) = resolved else {
        return roots;
    };
    for row in resolved.rows() {
        let Some(key) = row.path.first().map(String::as_str) else {
            continue;
        };
        if key != "allowed_roots" {
            if !["templates_dir", "data_dir", "log_root", "bd_executable"].contains(&key) {
                warnings.push(format!(
                    "{}: unknown key {}",
                    row.source,
                    row.path.join(".")
                ));
            }
            continue;
        }
        if row.path.len() != 2 {
            warnings.push(format!(
                "{}: invalid allowed_roots key {}",
                row.source,
                row.path.join(".")
            ));
            continue;
        }
        let name = row.path[1].clone();
        let source = row.source.to_string();
        if row.value == false {
            continue;
        }
        let default_path = if matches!(row.source.kind, sc_config::SourceKind::Default) {
            match name.as_str() {
                "sc-compose-templates" => Some(templates.to_path_buf()),
                "sc-compose-examples" => Some(data.join("examples")),
                _ => None,
            }
        } else {
            None
        };
        if default_path.as_ref().is_some_and(|path| {
            std::fs::metadata(path).is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        }) {
            continue;
        }
        let result = default_path
            .map_or_else(
                || {
                    row.value
                        .as_str()
                        .ok_or_else(|| "expected a path string or false".to_owned())
                        .and_then(|value| paths::resolve(value, &row.source, env))
                },
                Ok,
            )
            .and_then(|path| paths::directory(&path));
        match result {
            Ok(path) => roots.roots.push(AllowedRoot { name, path, source }),
            Err(reason) => {
                warnings.push(format!("{source} allowed_roots.{name}: {reason}"));
                roots.skipped.push(Skipped {
                    name,
                    source,
                    reason,
                });
            }
        }
    }
    roots
}

/// Load settings from the configured layers; unusable entries become warnings.
#[must_use]
pub fn load(start: &Path, env: &Environment) -> Settings {
    let shared = layers::Warnings::default();
    let first = layers::resolve(start, env, json!({}), &shared);
    let rows = first.as_ref().map_or_else(Vec::new, Resolved::rows);
    let mut warnings = Vec::new();
    let [templates, data, log, bd_executable] = [
        ("templates_dir", Some(defaults::TEMPLATE_DIR_ENV), false),
        ("data_dir", Some(defaults::DATA_DIR_ENV), false),
        ("log_root", Some(defaults::LOG_ROOT_ENV), false),
        ("bd_executable", None, true),
    ]
    .map(|(key, variable, executable)| {
        setting(&rows, key, variable, executable, env, &mut warnings)
    });
    let templates_dir = templates.unwrap_or_else(|| defaults::templates(env));
    let data_dir = data.unwrap_or_else(|| defaults::data(env));
    let log_root = log.unwrap_or_else(|| defaults::log(env));
    let resolved = layers::resolve(
        start,
        env,
        layers::root_defaults(&templates_dir, &data_dir),
        &shared,
    );
    let roots = collect_roots(resolved, env, &templates_dir, &data_dir, &mut warnings);
    for warning in shared.borrow().iter() {
        if !warnings.contains(warning) {
            warnings.push(warning.clone());
        }
    }
    Settings {
        roots,
        templates_dir,
        data_dir,
        log_root,
        bd_executable,
        warnings,
    }
}
