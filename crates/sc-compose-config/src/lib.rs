//! Layered configuration for the sc-compose adapters.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sc_config::ResolvedRow;

mod defaults;
mod layers;
mod paths;

fn display_windows_path(path: &str) -> String {
    if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    if let Some(disk) = path.strip_prefix(r"\\?\")
        && disk.as_bytes().get(..3).is_some_and(|prefix| {
            prefix[0].is_ascii_alphabetic() && prefix[1] == b':' && prefix[2] == b'\\'
        })
    {
        return disk.to_owned();
    }
    path.to_owned()
}

#[cfg(test)]
mod display_path_tests {
    #[test]
    fn converts_verbatim_disk_and_unc_but_preserves_devices() {
        assert_eq!(super::display_windows_path(r"\\?\C:\x"), r"C:\x");
        assert_eq!(
            super::display_windows_path(r"\\?\UNC\server\share\x"),
            r"\\server\share\x"
        );
        assert_eq!(
            super::display_windows_path(r"\\?\Volume{abc}\x"),
            r"\\?\Volume{abc}\x"
        );
        assert_eq!(super::display_windows_path(r"C:\x"), r"C:\x");
    }
}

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
    ///
    /// # Errors
    ///
    /// Returns the operating system error if the current directory cannot be read.
    pub fn from_process() -> std::io::Result<Self> {
        let vars: Vec<_> = std::env::vars_os().collect();
        let home = std::env::home_dir();
        let current_dir = std::env::current_dir()?;
        Ok(Self {
            home,
            vars,
            exe_dir: std::env::current_exe()
                .ok()
                .and_then(|path| path.parent().map(Path::to_path_buf)),
            current_dir,
        })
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
                display_windows_path(&root.path.display().to_string()),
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
        && !value.is_empty()
    {
        let path = PathBuf::from(value);
        return Some(if name == defaults::LOG_ROOT_ENV {
            path
        } else {
            env.current_dir.join(path)
        });
    }
    let row = rows.iter().find(|row| row.path == [key])?;
    let source = &row.source;
    let result = if executable {
        row.value
            .as_str()
            .ok_or_else(|| "expected a path string".to_owned())
            .and_then(|value| {
                if !value.is_empty() && !value.contains(['/', '\\']) && value != "~" {
                    Ok(PathBuf::from(value))
                } else {
                    let path = paths::resolve(value, source, env)?;
                    let path = path.canonicalize().map_err(|error| error.to_string())?;
                    if path.is_file() {
                        Ok(path)
                    } else {
                        Err("not a file".to_owned())
                    }
                }
            })
    } else {
        paths::directory_of(row, env)
    };
    match result {
        Ok(path) => Some(path),
        Err(error) => {
            warnings.push(format!("{source} {key}: {error}"));
            None
        }
    }
}

fn collect_roots(
    rows: Vec<ResolvedRow>,
    env: &Environment,
    templates: &Path,
    data: &Path,
    warnings: &mut Vec<String>,
) -> EffectiveRoots {
    let mut roots = EffectiveRoots::default();
    let mut decided = std::collections::BTreeSet::new();
    for row in rows {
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
        if decided.contains(&name) {
            continue;
        }
        if row.value == false {
            decided.insert(name);
            continue;
        }
        let result = paths::directory_of(&row, env);
        match result {
            Ok(path) => {
                decided.insert(name.clone());
                roots.roots.push(AllowedRoot { name, path, source });
            }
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
    add_builtin_roots(&mut roots, &decided, templates, data, warnings);
    roots.roots.sort_by(|a, b| a.name.cmp(&b.name));
    roots.skipped.sort_by(|a, b| a.name.cmp(&b.name));
    roots
}

fn add_builtin_roots(
    roots: &mut EffectiveRoots,
    decided: &std::collections::BTreeSet<String>,
    templates: &Path,
    data: &Path,
    warnings: &mut Vec<String>,
) {
    for (name, path) in [
        ("sc-compose-templates", templates.to_path_buf()),
        ("sc-compose-examples", data.join("examples")),
    ] {
        if decided.contains(name)
            || std::fs::metadata(&path)
                .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        {
            continue;
        }
        match paths::directory(&path) {
            Ok(path) => roots.roots.push(AllowedRoot {
                name: name.to_owned(),
                path,
                source: "default sc-compose".to_owned(),
            }),
            Err(reason) => {
                warnings.push(format!("default sc-compose allowed_roots.{name}: {reason}"));
                roots.skipped.push(Skipped {
                    name: name.to_owned(),
                    source: "default sc-compose".to_owned(),
                    reason,
                });
            }
        }
    }
}

/// Load settings from the configured layers; unusable entries become warnings.
#[must_use]
pub fn load(start: &Path, env: &Environment) -> Settings {
    let mut warnings = Vec::new();
    let rows = layers::resolve(start, env, &mut warnings);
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
    let roots = collect_roots(rows, env, &templates_dir, &data_dir, &mut warnings);
    Settings {
        roots,
        templates_dir,
        data_dir,
        log_root,
        bd_executable,
        warnings,
    }
}
