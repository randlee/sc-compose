//! Ordered, independently recoverable configuration sources.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use sc_config::{
    ConfigError, EnvSource, FileSource, Layer, LayerSource, Layers, Source, ValueSource,
};
use serde_json::Value;

use crate::{Environment, paths};

pub(crate) type Warnings = Rc<RefCell<Vec<String>>>;

const ALLOWED_ROOTS_PREFIX: &[u8] = b"SC_COMPOSE__ALLOWED_ROOTS__";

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
        .filter(|(name, _)| name.as_encoded_bytes().starts_with(ALLOWED_ROOTS_PREFIX))
        .cloned()
        .collect();
    layers = layers.push(Lenient {
        inner: EnvSource::new("SC_COMPOSE__", variables),
        label: "SC_COMPOSE__ environment".into(),
        warnings: Rc::clone(warnings),
    });
    layers.resolve()
}

pub(crate) fn resolve(
    start: &std::path::Path,
    env: &Environment,
    defaults: Value,
    warnings: &Warnings,
) -> Result<sc_config::Resolved, ConfigError> {
    let mut accepted = Vec::new();
    for path in files(start, env, warnings) {
        accepted.push(path);
        loop {
            let resolved = resolve_files(&accepted, env, defaults.clone(), &Warnings::default())?;
            let invalid = resolved
                .rows()
                .into_iter()
                .find(|row| row.path == ["allowed_roots"] && !row.value.is_object());
            let Some(row) = invalid else { break };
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
    resolve_files(&accepted, env, defaults, warnings)
}
