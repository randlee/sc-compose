//! Ordered, independently recoverable configuration sources.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use sc_config::{
    ConfigError, EnvSource, FileSource, Layer, LayerSource, Layers, Resolved, ResolvedRow, Source,
    ValueSource,
};
use serde_json::Value;

use crate::{Environment, paths};

pub(crate) type Warnings = Rc<RefCell<Vec<String>>>;

const ALLOWED_ROOTS_PREFIX: &str = "SC_COMPOSE__ALLOWED_ROOTS__";

struct Lenient<S> {
    inner: S,
    label: String,
    warnings: Warnings,
}

impl<S: LayerSource> LayerSource for Lenient<S> {
    fn load(&self, base: &Value) -> Result<Option<Layer>, ConfigError> {
        match self.inner.load(base) {
            Ok(layer) => Ok(layer),
            Err(error) => {
                let warning = format!("{}: {error}", self.label);
                self.warnings.borrow_mut().push(warning);
                Ok(None)
            }
        }
    }
}

fn file(layers: Layers, path: PathBuf, warnings: &Warnings) -> Layers {
    layers.push(Lenient {
        label: path.display().to_string(),
        inner: FileSource::new(path).optional(),
        warnings: Rc::clone(warnings),
    })
}

fn files(start: &std::path::Path, env: &Environment, warnings: &Warnings) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(home) = &env.home {
        let sc = home.join(".sc");
        let dropins = sc.join("sc-compose.d");
        match std::fs::read_dir(&dropins) {
            Ok(entries) => {
                let mut files = Vec::new();
                for entry in entries {
                    match entry {
                        Ok(entry) if entry.path().extension().is_some_and(|ext| ext == "toml") => {
                            files.push(entry.path());
                        }
                        Ok(_) => {}
                        Err(error) => warnings
                            .borrow_mut()
                            .push(format!("{}: {error}", dropins.display())),
                    }
                }
                files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
                paths.extend(files);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => warnings
                .borrow_mut()
                .push(format!("{}: {error}", dropins.display())),
        }
        paths.push(sc.join("sc-compose.toml"));
        paths.push(sc.join("sc-compose.local.toml"));
    }
    if let Some(project) = paths::project(start, env.home.as_deref()) {
        paths.push(project.join(".sc/sc-compose.toml"));
        paths.push(project.join(".sc/sc-compose.local.toml"));
    }
    paths
}

fn resolve_files(
    files: &[PathBuf],
    env: &Environment,
    defaults: Value,
    warnings: &Warnings,
) -> Result<sc_config::Resolved, ConfigError> {
    let mut layers = Layers::new().push(ValueSource::new(Source::default("sc-compose"), defaults));
    for path in files {
        layers = file(layers, path.clone(), warnings);
    }
    let variables = env
        .vars
        .iter()
        .filter_map(|(name, value)| {
            let prefix = name.as_encoded_bytes().get(..ALLOWED_ROOTS_PREFIX.len())?;
            if prefix != ALLOWED_ROOTS_PREFIX.as_bytes()
                && !(cfg!(windows) && prefix.eq_ignore_ascii_case(ALLOWED_ROOTS_PREFIX.as_bytes()))
            {
                return None;
            }
            #[cfg(windows)]
            if prefix != ALLOWED_ROOTS_PREFIX.as_bytes() {
                use std::os::windows::ffi::{OsStrExt, OsStringExt};
                let name = name.encode_wide().collect::<Vec<_>>();
                let normalized = ALLOWED_ROOTS_PREFIX
                    .encode_utf16()
                    .chain(name[ALLOWED_ROOTS_PREFIX.len()..].iter().copied())
                    .collect::<Vec<_>>();
                return Some((std::ffi::OsString::from_wide(&normalized), value.clone()));
            }
            Some((name.clone(), value.clone()))
        })
        .collect();
    layers = layers.push(Lenient {
        inner: EnvSource::new("SC_COMPOSE__", variables),
        label: "SC_COMPOSE__ environment".into(),
        warnings: Rc::clone(warnings),
    });
    layers.resolve()
}

fn remember_roots(history: &mut Vec<ResolvedRow>, resolved: &Resolved) {
    for row in resolved
        .rows()
        .into_iter()
        .filter(|row| row.path.first().is_some_and(|key| key == "allowed_roots"))
    {
        history.retain(|older| older.path != row.path || older.source != row.source);
        history.push(row);
    }
}

pub(crate) fn resolve(
    start: &std::path::Path,
    env: &Environment,
    defaults: Value,
    warnings: &Warnings,
) -> Result<Vec<ResolvedRow>, ConfigError> {
    let mut accepted = Vec::new();
    let mut history = Vec::new();
    for path in files(start, env, warnings) {
        accepted.push(path);
        loop {
            let resolved = resolve_files(&accepted, env, defaults.clone(), &Warnings::default())?;
            let invalid = resolved
                .rows()
                .into_iter()
                .find(|row| row.path == ["allowed_roots"] && !row.value.is_object());
            let Some(row) = invalid else {
                remember_roots(&mut history, &resolved);
                break;
            };
            warnings.borrow_mut().push(format!(
                "{}: allowed_roots must be a table; layer skipped",
                row.source
            ));
            let count = accepted.len();
            accepted.retain(|path| Source::file(path) != row.source);
            // Every retry removes a source; every prefix is checked before adding another.
            if accepted.len() == count {
                return Err(ConfigError::SourceFailed {
                    origin: row.source,
                    message: "cannot skip invalid allowed_roots source".into(),
                });
            }
        }
    }
    let resolved = resolve_files(&accepted, env, defaults, warnings)?;
    remember_roots(&mut history, &resolved);
    let mut rows: Vec<_> = resolved
        .rows()
        .into_iter()
        .filter(|row| row.path.first().is_none_or(|key| key != "allowed_roots"))
        .collect();
    rows.extend(history.into_iter().rev());
    // Stable sorting preserves newest-first priority for the same key.
    rows.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(rows)
}
