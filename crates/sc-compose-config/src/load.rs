//! Layer collection and effective configuration resolution.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use sc_config::Layers;
use serde_json::Value;

use crate::files::LenientFile;
use crate::{AllowedRoot, ConfigWarning, LoadContext, Resolved, SettingSource, Settings};

struct Loader<'a> {
    ctx: &'a LoadContext,
    warnings: Rc<RefCell<Vec<ConfigWarning>>>,
    roots: BTreeMap<String, Option<Root>>,
    templates_dir: Option<Resolved<PathBuf>>,
    data_dir: Option<Resolved<PathBuf>>,
    log_root: Resolved<PathBuf>,
    bd_executable: Option<Resolved<PathBuf>>,
    default_templates: Option<Resolved<PathBuf>>,
    default_data: Option<Resolved<PathBuf>>,
}

struct Root {
    path: PathBuf,
    display: PathBuf,
    source: SettingSource,
}

fn display_path(path: &Path) -> PathBuf {
    path.components()
        .filter(|component| {
            !matches!(component, std::path::Component::CurDir)
                && !matches!(component, std::path::Component::Normal(value) if *value == ".")
        })
        .collect()
}

#[cfg(windows)]
fn canonical_display_with(
    path: &Path,
    canonicalize: impl FnOnce(&Path) -> std::io::Result<PathBuf>,
) -> PathBuf {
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
    if canonicalize(&shortened).ok().as_deref() == Some(path) {
        shortened
    } else {
        path.to_path_buf()
    }
}

fn canonical_display(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        canonical_display_with(path, Path::canonicalize)
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

fn builtin(value: PathBuf) -> Resolved<PathBuf> {
    Resolved {
        value,
        source: SettingSource::BuiltIn,
    }
}

fn env_path(ctx: &LoadContext, name: &str) -> Option<PathBuf> {
    ctx.environment
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| PathBuf::from(value))
}

fn platform_data(ctx: &LoadContext) -> Option<PathBuf> {
    if cfg!(windows) {
        env_path(ctx, "APPDATA").or_else(|| env_path(ctx, "LOCALAPPDATA"))
    } else if cfg!(target_os = "macos") {
        ctx.home
            .as_ref()
            .map(|home| home.join("Library/Application Support"))
    } else {
        env_path(ctx, "XDG_DATA_HOME")
            .or_else(|| ctx.home.as_ref().map(|home| home.join(".local/share")))
    }
}

fn resolve_path(ctx: &LoadContext, base: &Path, value: &str) -> Option<PathBuf> {
    let path = Path::new(value);
    if value == "~" {
        return ctx.home.clone();
    }
    if let Ok(rest) = path.strip_prefix("~") {
        return ctx.home.as_ref().map(|home| home.join(rest));
    }
    Some(if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    })
}

fn dropin_paths(
    dir: &Path,
    entries: impl Iterator<Item = std::io::Result<PathBuf>>,
    warnings: &mut Vec<ConfigWarning>,
) -> Vec<PathBuf> {
    let mut paths = entries
        .filter_map(|entry| match entry {
            Ok(path) => Some(path),
            Err(error) => {
                warnings.push(ConfigWarning::FileUnreadable {
                    path: dir.to_path_buf(),
                    message: error.to_string(),
                });
                None
            }
        })
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect::<Vec<_>>();
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    paths
}

/// Load every available configuration layer. Problems become warnings.
#[must_use]
pub fn load(ctx: &LoadContext) -> Settings {
    let default_templates =
        platform_data(ctx).map(|path| builtin(path.join("sc-compose/templates")));
    let default_data = ctx
        .exe_dir
        .as_ref()
        .map(|path| builtin(path.join("../share/sc-compose")));
    let warnings = if ctx.current_dir.is_none() {
        vec![ConfigWarning::FileUnreadable {
            path: ctx.workspace_root.clone(),
            message: "cannot determine current directory; using workspace root".to_owned(),
        }]
    } else {
        Vec::new()
    };
    let mut loader = Loader {
        ctx,
        warnings: Rc::new(RefCell::new(warnings)),
        roots: BTreeMap::new(),
        templates_dir: default_templates.clone(),
        data_dir: default_data.clone(),
        log_root: builtin(ctx.current_dir_or_workspace().join(".sc-compose")),
        bd_executable: None,
        default_templates,
        default_data,
    };
    loader.files();
    loader.environment();
    loader.finish()
}

impl Loader<'_> {
    fn file(&mut self, path: PathBuf, base: &Path, source: &SettingSource) {
        let display_path = match source {
            SettingSource::DropIn(path)
            | SettingSource::User(path)
            | SettingSource::Project(path)
            | SettingSource::Local(path) => path.clone(),
            _ => path.clone(),
        };
        let layer = LenientFile {
            path,
            display_path: display_path.clone(),
            warnings: Rc::clone(&self.warnings),
        };
        match Layers::new().push(layer).resolve() {
            Ok(resolved) => {
                if let Some(entries) = resolved.value.as_object() {
                    for (key, value) in entries {
                        self.apply(key, value, base, source);
                    }
                }
            }
            Err(error) => self
                .warnings
                .borrow_mut()
                .push(ConfigWarning::FileUnreadable {
                    path: display_path,
                    message: error.to_string(),
                }),
        }
    }

    fn files(&mut self) {
        if let Some(home) = &self.ctx.home {
            let dir = home.join(".sc/sc-compose.d");
            match std::fs::read_dir(&dir) {
                Ok(entries) => {
                    let paths = dropin_paths(
                        &dir,
                        entries.map(|entry| entry.map(|entry| entry.path())),
                        &mut self.warnings.borrow_mut(),
                    );
                    for path in paths {
                        self.file(path.clone(), home, &SettingSource::DropIn(path));
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => self
                    .warnings
                    .borrow_mut()
                    .push(ConfigWarning::FileUnreadable {
                        path: dir,
                        message: error.to_string(),
                    }),
            }
            for name in ["sc-compose.toml", "sc-compose.local.toml"] {
                let path = home.join(".sc").join(name);
                self.file(path.clone(), home, &SettingSource::User(path));
            }
        }
        if let Some(project) = self
            .ctx
            .workspace_root
            .ancestors()
            .find(|dir| dir.join(".sc").is_dir())
            .filter(|dir| {
                self.ctx
                    .home
                    .as_ref()
                    .and_then(|home| home.canonicalize().ok())
                    .as_deref()
                    != Some(*dir)
            })
        {
            let display = self
                .ctx
                .workspace_display_root
                .as_ref()
                .and_then(|workspace| {
                    workspace
                        .ancestors()
                        .find(|candidate| candidate.canonicalize().ok().as_deref() == Some(project))
                })
                .map_or_else(|| canonical_display(project), Path::to_path_buf);
            let path = project.join(".sc/sc-compose.toml");
            self.file(
                path,
                &display,
                &SettingSource::Project(display.join(".sc").join("sc-compose.toml")),
            );
            let path = project.join(".sc/sc-compose.local.toml");
            self.file(
                path,
                &display,
                &SettingSource::Local(display.join(".sc").join("sc-compose.local.toml")),
            );
        }
    }

    fn apply(&mut self, key: &str, value: &Value, base: &Path, source: &SettingSource) {
        if key == "allowed_roots" {
            if let Some(roots) = value.as_object() {
                for (name, value) in roots {
                    self.root(name, value, base, source);
                }
            } else {
                self.invalid(key, source, "expected a table");
            }
            return;
        }
        if !matches!(
            key,
            "templates_dir" | "data_dir" | "log_root" | "bd_executable"
        ) {
            self.warnings.borrow_mut().push(ConfigWarning::UnknownKey {
                key: key.into(),
                source: source.clone(),
            });
            return;
        }
        let Some(path) = value
            .as_str()
            .filter(|value| !value.is_empty())
            .and_then(|value| resolve_path(self.ctx, base, value))
        else {
            self.invalid(key, source, "expected a usable path");
            self.set_path(key, None);
            return;
        };
        let resolved = Resolved {
            value: path,
            source: source.clone(),
        };
        self.set_path(key, Some(resolved));
    }

    fn set_path(&mut self, key: &str, value: Option<Resolved<PathBuf>>) {
        match key {
            "templates_dir" => {
                self.templates_dir = value.or_else(|| self.default_templates.clone());
            }
            "data_dir" => self.data_dir = value.or_else(|| self.default_data.clone()),
            "log_root" => {
                self.log_root = value.unwrap_or_else(|| {
                    builtin(self.ctx.current_dir_or_workspace().join(".sc-compose"))
                });
            }
            "bd_executable" => self.bd_executable = value,
            _ => unreachable!(),
        }
    }

    fn invalid(&self, key: &str, source: &SettingSource, message: &str) {
        self.warnings
            .borrow_mut()
            .push(ConfigWarning::InvalidValue {
                key: key.into(),
                source: source.clone(),
                message: message.into(),
            });
    }

    fn root(&mut self, name: &str, value: &Value, base: &Path, source: &SettingSource) {
        if value == &Value::Bool(false) {
            self.roots.insert(name.into(), None);
            return;
        }
        let Some(path) = value
            .as_str()
            .filter(|value| !value.is_empty())
            .and_then(|value| resolve_path(self.ctx, base, value))
        else {
            self.invalid(
                &format!("allowed_roots.{name}"),
                source,
                "expected a path or false",
            );
            return;
        };
        match path.canonicalize() {
            Ok(canonical) if canonical.is_dir() => {
                self.roots.insert(
                    name.into(),
                    Some(Root {
                        path: canonical,
                        display: display_path(&path),
                        source: source.clone(),
                    }),
                );
            }
            Ok(_) => {
                self.roots.insert(name.into(), None);
                self.warnings
                    .borrow_mut()
                    .push(ConfigWarning::RootNotFolder {
                        name: name.into(),
                        path,
                        source: source.clone(),
                    });
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.roots.insert(name.into(), None);
                self.warnings.borrow_mut().push(ConfigWarning::RootMissing {
                    name: name.into(),
                    path,
                    source: source.clone(),
                });
            }
            Err(error) => {
                self.roots.insert(name.into(), None);
                self.invalid(&format!("allowed_roots.{name}"), source, &error.to_string());
            }
        }
    }

    fn environment(&mut self) {
        let mut entries = self.ctx.environment.iter().collect::<Vec<_>>();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, value) in entries {
            let Some(name) = key.to_str() else { continue };
            let source = SettingSource::Env(name.into());
            let Some(value) = value.to_str() else {
                if let Some(root) = name.strip_prefix("SC_COMPOSE__ALLOWED_ROOTS__") {
                    self.root(
                        &root.to_ascii_lowercase(),
                        &Value::Null,
                        &self.ctx.workspace_root,
                        &source,
                    );
                } else if let Some(key) = name.strip_prefix("SC_COMPOSE__") {
                    self.apply(
                        &key.to_ascii_lowercase(),
                        &Value::Null,
                        &self.ctx.workspace_root,
                        &source,
                    );
                }
                continue;
            };
            let base = self
                .ctx
                .workspace_display_root
                .as_ref()
                .unwrap_or(&self.ctx.workspace_root);
            if let Some(root) = name.strip_prefix("SC_COMPOSE__ALLOWED_ROOTS__") {
                let value = if value == "false" {
                    Value::Bool(false)
                } else {
                    Value::String(value.into())
                };
                self.root(&root.to_ascii_lowercase(), &value, base, &source);
            } else if let Some(key) = name.strip_prefix("SC_COMPOSE__") {
                self.apply(
                    &key.to_ascii_lowercase(),
                    &Value::String(value.into()),
                    base,
                    &source,
                );
            }
        }
        self.legacy_environment();
    }

    fn legacy_environment(&mut self) {
        for (env, key) in [
            (crate::TEMPLATE_DIR_ENV, "templates_dir"),
            (crate::DATA_DIR_ENV, "data_dir"),
            (crate::LOG_ROOT_ENV, "log_root"),
        ] {
            if let Some(path) = env_path(self.ctx, env) {
                if path.as_os_str().is_empty() || path.as_os_str().to_str().is_none() {
                    self.invalid(
                        key,
                        &SettingSource::Env(env.into()),
                        "expected a usable path",
                    );
                    self.set_path(key, None);
                    continue;
                }
                let value = if key == "log_root" || path.is_absolute() {
                    path
                } else {
                    self.ctx.current_dir_or_workspace().join(path)
                };
                let resolved = Resolved {
                    value,
                    source: SettingSource::Env(env.into()),
                };
                self.set_path(key, Some(resolved));
            }
        }
    }

    fn finish(mut self) -> Settings {
        let mut defaults = BTreeMap::new();
        if let Some(path) = &self.templates_dir
            && let Ok(canonical) = path.value.canonicalize()
            && canonical.is_dir()
        {
            defaults.insert(
                "sc-compose-templates".to_owned(),
                Root {
                    path: canonical,
                    display: display_path(&path.value),
                    source: SettingSource::BuiltIn,
                },
            );
        }
        if let Some(path) = crate::examples_dir(self.data_dir.as_ref())
            && let Ok(canonical) = path.canonicalize()
            && canonical.is_dir()
        {
            defaults.insert(
                "sc-compose-examples".to_owned(),
                Root {
                    path: canonical,
                    display: display_path(&path),
                    source: SettingSource::BuiltIn,
                },
            );
        }
        for (name, path) in self.roots {
            if let Some(path) = path {
                defaults.insert(name, path);
            } else {
                defaults.remove(&name);
            }
        }
        let allowed_roots = defaults
            .into_iter()
            .map(|(name, root)| AllowedRoot {
                name,
                path: root.path,
                display_path: root.display,
                source: root.source,
            })
            .collect();
        Settings {
            allowed_roots,
            templates_dir: self.templates_dir.take(),
            data_dir: self.data_dir.take(),
            log_root: self.log_root,
            bd_executable: self.bd_executable,
            warnings: self.warnings.take(),
        }
    }
}

impl Settings {
    /// Describe effective and skipped roots for confinement diagnostics.
    #[must_use]
    pub fn root_report(&self) -> Vec<String> {
        let mut lines = self
            .allowed_roots
            .iter()
            .map(|root| {
                format!(
                    "{}: {} ({})",
                    root.name,
                    root.display_path.display(),
                    root.source
                )
            })
            .collect::<Vec<_>>();
        for warning in &self.warnings {
            if let ConfigWarning::RootMissing { name, path, source }
            | ConfigWarning::RootNotFolder { name, path, source } = warning
            {
                lines.push(format!("{name}: {} ({source}, skipped)", path.display()));
            } else if let ConfigWarning::InvalidValue {
                key,
                source,
                message,
            } = warning
                && key.starts_with("allowed_roots.")
            {
                lines.push(format!("{key}: {message} ({source}, skipped)"));
            }
        }
        lines
    }
}

#[cfg(test)]
mod dropin_tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn canonical_display_disk_round_trips_and_refuses_a_mismatch() {
        let temp = tempfile::tempdir().unwrap();
        let canonical = temp.path().canonicalize().unwrap();
        let shortened = super::canonical_display(&canonical);
        assert!(!shortened.to_string_lossy().starts_with(r"\\?\"));
        assert_eq!(shortened.canonicalize().unwrap(), canonical);

        let fallback =
            super::canonical_display_with(&canonical, |_| Ok(PathBuf::from(r"C:\different")));
        assert_eq!(fallback, canonical);
    }

    #[cfg(windows)]
    #[test]
    fn canonical_display_unc_requires_an_exact_round_trip() {
        let canonical = Path::new(r"\\?\UNC\server\share\project");
        let shortened = super::canonical_display_with(canonical, |path| {
            assert_eq!(path, Path::new(r"\\server\share\project"));
            Ok(canonical.to_path_buf())
        });
        assert_eq!(shortened, Path::new(r"\\server\share\project"));
        let fallback = super::canonical_display_with(canonical, |_| {
            Err(std::io::Error::other("controlled mismatch"))
        });
        assert_eq!(fallback, canonical);
    }

    #[test]
    fn failed_entry_warns_and_keeps_other_entries() {
        let dir = Path::new("dropins");
        let entries = vec![
            Err(std::io::Error::other("controlled entry failure")),
            Ok(dir.join("valid.toml")),
        ];
        let mut warnings = Vec::new();
        assert_eq!(
            dropin_paths(dir, entries.into_iter(), &mut warnings),
            vec![dir.join("valid.toml")]
        );
        assert!(
            matches!(warnings.as_slice(), [ConfigWarning::FileUnreadable { path, message }] if path == dir && message.contains("controlled entry failure"))
        );
    }
}
