//! Ordered, independently recoverable configuration sources.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use sc_config::{
    ConfigError, EnvSource, FileSource, Layer, LayerSource, Layers, Source, ValueSource,
};
use serde_json::{Value, json};

use crate::{Environment, paths};

pub(crate) type Warnings = Rc<RefCell<Vec<String>>>;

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
                let mut warnings = self.warnings.borrow_mut();
                if !warnings.contains(&warning) {
                    warnings.push(warning);
                }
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

pub(crate) fn resolve(
    start: &std::path::Path,
    env: &Environment,
    defaults: Value,
    warnings: &Warnings,
) -> Option<sc_config::Resolved> {
    let mut layers = Layers::new().push(ValueSource::new(Source::default("sc-compose"), defaults));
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
                for path in files {
                    layers = file(layers, path, warnings);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => warnings
                .borrow_mut()
                .push(format!("{}: {error}", dropins.display())),
        }
        layers = file(layers, sc.join("sc-compose.toml"), warnings);
        layers = file(layers, sc.join("sc-compose.local.toml"), warnings);
    }
    if let Some(project) = paths::project(start, env.home.as_deref()) {
        layers = file(layers, project.join(".sc/sc-compose.toml"), warnings);
        layers = file(layers, project.join(".sc/sc-compose.local.toml"), warnings);
    }
    let variables = env
        .vars
        .iter()
        .filter(|(name, _)| {
            name.to_str()
                .is_none_or(|key| !key.eq_ignore_ascii_case("SC_COMPOSE__BD_EXECUTABLE"))
        })
        .cloned()
        .collect();
    layers = layers.push(Lenient {
        inner: EnvSource::new("SC_COMPOSE__", variables),
        label: "SC_COMPOSE__ environment".into(),
        warnings: Rc::clone(warnings),
    });
    match layers.resolve() {
        Ok(value) => Some(value),
        Err(error) => {
            warnings.borrow_mut().push(error.to_string());
            None
        }
    }
}

pub(crate) fn root_defaults(templates: &std::path::Path, data: &std::path::Path) -> Value {
    json!({"allowed_roots": {
        "sc-compose-templates": templates.to_str().unwrap_or_default(),
        "sc-compose-examples": data.join("examples").to_str().unwrap_or_default()
    }})
}
