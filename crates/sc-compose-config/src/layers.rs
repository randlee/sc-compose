//! Ordered, independently recoverable configuration sources.

use std::path::PathBuf;

use sc_config::{
    ConfigError, EnvSource, FileSource, Layers, Resolved, ResolvedRow, Source, ValueSource,
};
use serde_json::Value;

use crate::{Environment, paths};

const ALLOWED_ROOTS_PREFIX: &str = "SC_COMPOSE__ALLOWED_ROOTS__";

fn files(start: &std::path::Path, env: &Environment, warnings: &mut Vec<String>) -> Vec<PathBuf> {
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
                        Err(error) => warnings.push(format!("{}: {error}", dropins.display())),
                    }
                }
                files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
                paths.extend(files);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => warnings.push(format!("{}: {error}", dropins.display())),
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

fn append_layer(
    rows: &mut Vec<ResolvedRow>,
    resolved: Result<Resolved, ConfigError>,
    label: &str,
    warnings: &mut Vec<String>,
) {
    match resolved {
        Ok(resolved) => {
            let layer = resolved.rows();
            if let Some(row) = layer
                .iter()
                .find(|row| row.path == ["allowed_roots"] && !row.value.is_object())
            {
                warnings.push(format!(
                    "{}: allowed_roots must be a table; layer skipped",
                    row.source
                ));
            } else {
                rows.extend(
                    layer
                        .into_iter()
                        .filter(|row| row.path != ["allowed_roots"]),
                );
            }
        }
        Err(error) => warnings.push(format!("{label}: {error}")),
    }
}

pub(crate) fn resolve(
    start: &std::path::Path,
    env: &Environment,
    defaults: Value,
    warnings: &mut Vec<String>,
) -> Vec<ResolvedRow> {
    let mut rows = Vec::new();
    append_layer(
        &mut rows,
        Layers::new()
            .push(ValueSource::new(Source::default("sc-compose"), defaults))
            .resolve(),
        "sc-compose defaults",
        warnings,
    );
    for path in files(start, env, warnings) {
        let label = path.display().to_string();
        append_layer(
            &mut rows,
            Layers::new()
                .push(FileSource::new(path).optional())
                .resolve(),
            &label,
            warnings,
        );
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
    append_layer(
        &mut rows,
        Layers::new()
            .push(EnvSource::new("SC_COMPOSE__", variables))
            .resolve(),
        "SC_COMPOSE__ environment",
        warnings,
    );
    rows.reverse();
    // Stable sorting preserves newest-first priority for the same key.
    rows.sort_by(|a, b| a.path.cmp(&b.path));
    rows
}
