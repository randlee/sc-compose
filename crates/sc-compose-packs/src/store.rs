use crate::messages::{
    EXAMPLE_PACK_NAME, FAILED_TO_COPY, FAILED_TO_CREATE, FAILED_TO_CREATE_2, FAILED_TO_ENUMERATE,
    FAILED_TO_INSPECT, FAILED_TO_PARSE, FAILED_TO_READ_2, FAILED_TO_RESOLVE, FAILED_TO_RESOLVE_2,
    FAILED_TO_WRITE, INVALID_TEMPLATE_JSON,
};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{PackError, PackErrorKind, Result, ctx, pack_error, pack_error_kind};

macro_rules! pack_error { ($($arg:tt)*) => { crate::pack_error(PackErrorKind::InvalidName, &format!($($arg)*)) }; }
use sc_composer::{InputValue, VariableName, is_j2_template};
use serde::Deserialize;

const TEMPLATE_ROOT_README: &str = "# sc-compose templates\n\n\
Add one directory per user template under this root.\n\
\n\
- `sc-compose templates list` discovers template directory names here.\n\
- `sc-compose templates <name>` renders the single root-level `*.j2` file in the pack.\n\
- `sc-compose templates add <src> [name]` imports a file or directory as one pack.\n";

/// Select the settings-backed pack store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreKind {
    /// Bundled examples.
    Examples,
    /// User templates.
    Templates,
}

#[derive(Clone, Debug)]
pub struct TemplateStore {
    pub source_dir: PathBuf,
    kind: StoreKind,
}

#[derive(Clone, Debug)]
pub struct TemplateMeta {
    pub name: String,
    pub path: PathBuf,
    pub description: Option<String>,
    pub version: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TemplatePack {
    pub root: PathBuf,
    pub template_path: PathBuf,
    pub input_defaults: BTreeMap<VariableName, InputValue>,
}

#[derive(Clone, Debug)]
pub struct TemplateAddResult {
    pub name: String,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub changed: bool,
}

#[derive(Debug, Default, Deserialize)]
struct TemplateManifest {
    description: Option<String>,
    version: Option<String>,
    #[serde(default)]
    input_defaults: BTreeMap<String, serde_json::Value>,
}

impl TemplateStore {
    /// Select the store directory from a settings snapshot, if available.
    #[must_use]
    pub fn from_settings(settings: &sc_compose_config::Settings, kind: StoreKind) -> Option<Self> {
        let source_dir = match kind {
            StoreKind::Examples => settings.examples_dir(),
            StoreKind::Templates => settings.templates_dir.clone(),
        }?;
        Some(Self { source_dir, kind })
    }

    /// Create an example store at the resolved examples directory.
    #[must_use]
    pub fn examples(source_dir: PathBuf) -> Self {
        Self {
            source_dir,
            kind: StoreKind::Examples,
        }
    }

    /// Create a template store at the resolved templates directory.
    #[must_use]
    pub fn templates(source_dir: PathBuf) -> Self {
        Self {
            source_dir,
            kind: StoreKind::Templates,
        }
    }

    fn require(&self, kind: StoreKind, operation: &str) -> Result<()> {
        if self.kind == kind {
            Ok(())
        } else {
            let noun = match kind {
                StoreKind::Examples => "an examples",
                StoreKind::Templates => "a templates",
            };
            Err(pack_error!(
                "TemplateStore::{operation} requires {noun} store"
            ))
        }
    }

    fn ensure_templates_root(&self) -> Result<()> {
        fs::create_dir_all(&self.source_dir)
            .map_err(ctx(FAILED_TO_CREATE, &[&self.source_dir.display()]))?;
        let readme = self.source_dir.join("README.md");
        if !readme.exists() {
            fs::write(&readme, TEMPLATE_ROOT_README)
                .map_err(ctx(FAILED_TO_WRITE, &[&readme.display()]))?;
        }
        Ok(())
    }

    /// List packs in name order.
    ///
    /// # Errors
    /// Returns an error if discovery or metadata parsing fails.
    pub fn list(&self) -> Result<Vec<TemplateMeta>> {
        if optional_metadata(&self.source_dir)?.is_none() {
            return Ok(Vec::new());
        }

        let mut packs = match self.kind {
            StoreKind::Examples => self.list_examples()?,
            StoreKind::Templates => self.list_templates()?,
        };
        packs.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(packs)
    }

    /// Find a named example.
    ///
    /// # Errors
    /// Returns an error for the wrong store kind, a collision, or a read failure.
    pub fn get_example(&self, name: &str) -> Result<Option<TemplatePack>> {
        self.require(StoreKind::Examples, "get_example")?;
        if optional_metadata(&self.source_dir)?.is_none() {
            return Ok(None);
        }

        let Some(path) = self.discover_example_entries()?.remove(name) else {
            return Ok(None);
        };
        Ok(Some(TemplatePack {
            root: self.source_dir.clone(),
            template_path: PathBuf::from(path.file_name().unwrap_or_default()),
            input_defaults: BTreeMap::default(),
        }))
    }

    /// Find a named template and its entry point.
    ///
    /// # Errors
    /// Returns a parse error or a not-renderable error when the pack is invalid.
    pub fn get_template(&self, name: &str) -> Result<Option<TemplatePack>> {
        self.require(StoreKind::Templates, "get_template")?;
        validate_pack_name(name)?;
        let path = self.source_dir.join(name);
        if optional_metadata(&path)?.is_some_and(|metadata| metadata.is_dir()) {
            load_template_pack(&path).map(Some)
        } else {
            Ok(None)
        }
    }

    /// Import a template pack from a file or directory.
    ///
    /// # Errors
    /// Returns an error for an existing destination or a failed import.
    pub fn add(&self, source: &Path, requested_name: Option<&str>) -> Result<TemplateAddResult> {
        self.require(StoreKind::Templates, "add")?;
        self.ensure_templates_root()?;

        if fs::symlink_metadata(source)
            .map_err(ctx(FAILED_TO_INSPECT, &[&source.display()]))?
            .file_type()
            .is_symlink()
            && source.is_dir()
        {
            return Err(pack_error!(
                "directory symlink is not supported: {}",
                source.display()
            ));
        }

        let source =
            fs::canonicalize(source).map_err(ctx(FAILED_TO_RESOLVE, &[&source.display()]))?;
        let pack_name = if let Some(name) = requested_name {
            name.to_owned()
        } else {
            let name = default_pack_name(&source);
            if name.is_empty() {
                return Err(pack_error!(
                    "source has no usable name; pass an explicit name"
                ));
            }
            name
        };
        validate_pack_name(&pack_name)?;
        let destination = self.source_dir.join(&pack_name);
        let root = fs::canonicalize(&self.source_dir)
            .map_err(ctx(FAILED_TO_RESOLVE_2, &[&self.source_dir.display()]))?;
        if source.is_dir() && root.join(&pack_name).starts_with(&source) {
            return Err(pack_error!(
                "destination must be outside the source directory"
            ));
        }

        copy_import(&source, &destination)?;

        Ok(TemplateAddResult {
            name: pack_name,
            source,
            destination,
            changed: true,
        })
    }

    fn list_examples(&self) -> Result<Vec<TemplateMeta>> {
        Ok(self
            .discover_example_entries()?
            .into_iter()
            .map(|(name, path)| TemplateMeta {
                name,
                path,
                description: None,
                version: None,
            })
            .collect())
    }

    fn discover_example_entries(&self) -> Result<BTreeMap<String, PathBuf>> {
        let mut entries = BTreeMap::<String, Vec<PathBuf>>::new();
        for entry in read_directory(&self.source_dir)? {
            let entry = entry?;
            let path = entry.path();
            if optional_metadata(&path)?.is_some_and(|metadata| metadata.is_file())
                && let Some(name) = example_name_for_path(&path)
            {
                entries.entry(name).or_default().push(path);
            }
        }
        entries
            .into_iter()
            .map(|(name, paths)| {
                let [path] = paths.as_slice() else {
                    return Err(example_name_collision_error(&name, paths));
                };
                Ok((name, path.clone()))
            })
            .collect()
    }

    fn list_templates(&self) -> Result<Vec<TemplateMeta>> {
        let mut packs = Vec::new();
        for entry in read_directory(&self.source_dir)? {
            let entry = entry?;
            let path = entry.path();
            if !optional_metadata(&path)?.is_some_and(|metadata| metadata.is_dir()) {
                continue;
            }
            let name = path
                .file_name()
                .and_then(OsStr::to_str)
                .ok_or_else(|| pack_error!("invalid template directory name {}", path.display()))?
                .to_owned();
            let manifest = load_manifest(&path)?;
            packs.push(TemplateMeta {
                name,
                path,
                description: manifest.description,
                version: manifest.version,
            });
        }
        Ok(packs)
    }
}

fn optional_metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ctx(FAILED_TO_INSPECT, &[&path.display()])(error)),
    }
}

fn read_directory(path: &Path) -> Result<impl Iterator<Item = Result<fs::DirEntry>> + '_> {
    let entries = fs::read_dir(path).map_err(ctx(FAILED_TO_READ_2, &[&path.display()]))?;
    Ok(entries.map(|entry| entry.map_err(ctx(FAILED_TO_ENUMERATE, &[&path.display()]))))
}

fn validate_pack_name(name: &str) -> Result<()> {
    let bytes = name.as_bytes();
    let drive_prefix = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\', '\0'])
        || drive_prefix
    {
        return Err(pack_error!(
            "invalid template pack name {name:?}; use a single name without path separators or a drive prefix"
        ));
    }
    Ok(())
}

fn load_template_pack(path: &Path) -> Result<TemplatePack> {
    let manifest = load_manifest(path)?;
    let input_defaults = validate_manifest_defaults(manifest.input_defaults)?;
    let template_path = resolve_template_entrypoint(path)?;
    Ok(TemplatePack {
        root: path.to_path_buf(),
        template_path,
        input_defaults,
    })
}

fn example_name_for_path(path: &Path) -> Option<String> {
    if !is_j2_template(path) {
        return None;
    }

    let without_j2 = path.file_stem()?.to_str()?;
    let stem = Path::new(without_j2)
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or(without_j2);
    Some(stem.to_owned())
}

fn default_pack_name(source: &Path) -> String {
    if source.is_dir() {
        return source
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_owned();
    }

    example_name_for_path(source).unwrap_or_else(|| {
        source
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_owned()
    })
}

fn example_name_collision_error(name: &str, mut paths: Vec<PathBuf>) -> PackError {
    paths.sort();
    pack_error(
        PackErrorKind::Collision,
        &sc_error::fill(
            EXAMPLE_PACK_NAME,
            &[
                &name,
                &paths
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
            ],
        ),
    )
}

fn load_manifest(path: &Path) -> Result<TemplateManifest> {
    let manifest_path = path.join("template.json");
    let contents = match fs::read_to_string(&manifest_path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(TemplateManifest::default());
        }
        Err(error) => {
            return Err(ctx(FAILED_TO_READ_2, &[&manifest_path.display()])(error));
        }
    };
    serde_json::from_str::<TemplateManifest>(&contents)
        .map_err(ctx(FAILED_TO_PARSE, &[&manifest_path.display()]))
}

fn validate_manifest_defaults(
    input_defaults: BTreeMap<String, serde_json::Value>,
) -> Result<BTreeMap<VariableName, InputValue>> {
    input_defaults
        .into_iter()
        .map(|(key, value)| {
            VariableName::new(key.clone())
                .map(|name| (name, value))
                .map_err(|error| {
                    pack_error(
                        PackErrorKind::Manifest,
                        &sc_error::fill(INVALID_TEMPLATE_JSON, &[&key, &error]),
                    )
                })
        })
        .collect()
}

fn resolve_template_entrypoint(path: &Path) -> Result<PathBuf> {
    let mut templates = Vec::new();
    for entry in read_directory(path)? {
        let entry = entry?;
        let entry_path = entry.path();
        if optional_metadata(&entry_path)?.is_some_and(|metadata| metadata.is_file())
            && is_j2_template(&entry_path)
        {
            templates.push(PathBuf::from(entry.file_name()));
        }
    }

    match templates.len() {
        1 => Ok(templates.remove(0)),
        count => {
            let hint = if count == 0 {
                "add a root .j2 file"
            } else {
                "keep exactly one root .j2 file"
            };
            Err(crate::pack_error(PackErrorKind::NotRenderable, &format!(
                "template pack {} is not renderable because it has {count} root-level `*.j2` files",
                path.display()
            )).with_detail(sc_composer::RecoveryHints(vec![sc_composer::RecoveryHint::new(
                sc_composer::RecoveryHintKind::ReviewConfiguration { key: hint.to_owned() },
            )])))
        }
    }
}

fn copy_import(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir(destination).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            sc_composer::codes::err_config_template_exists(destination.display())
                .with_detail(PackErrorKind::AlreadyExists)
                .with_detail(sc_composer::RecoveryHints(vec![
                    sc_composer::RecoveryHint::new(sc_composer::RecoveryHintKind::InspectPath {
                        path: destination.to_path_buf(),
                    }),
                    sc_composer::RecoveryHint::new(
                        sc_composer::RecoveryHintKind::ReviewConfiguration {
                            key: "delete the existing template or use a different name".to_owned(),
                        },
                    ),
                ]))
        } else {
            ctx(FAILED_TO_CREATE_2, &[&destination.display()])(error)
        }
    })?;
    let result = if source.is_dir() {
        copy_directory_recursive(source, destination)
    } else {
        copy_file(
            source,
            &destination.join(source.file_name().unwrap_or_default()),
            destination,
        )
    };
    finish_import(result, destination, || fs::remove_dir_all(destination))
}

fn finish_import(
    result: Result<()>,
    destination: &Path,
    cleanup: impl FnOnce() -> std::io::Result<()>,
) -> Result<()> {
    if let Err(error) = result {
        if let Err(cleanup) = cleanup() {
            let kind = pack_error_kind(&error).unwrap_or(PackErrorKind::Manifest);
            let message = format!(
                "failed to remove partial import {}: {cleanup}",
                destination.display()
            );
            let hints = sc_composer::recovery_hints(&error).to_vec();
            let rollback = if kind == PackErrorKind::AlreadyExists {
                sc_composer::codes::err_config_template_exists(destination.display())
                    .with_message(&message)
            } else {
                crate::kind_code(kind)(&message)
            };
            return Err(rollback
                .with_detail(kind)
                .with_detail(sc_composer::RecoveryHints(hints))
                .with_source(error));
        }
        return Err(error);
    }
    Ok(())
}

fn copy_directory_recursive(source: &Path, destination: &Path) -> Result<()> {
    for entry in read_directory(source)? {
        let entry = entry?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        if entry
            .file_type()
            .map_err(ctx(FAILED_TO_INSPECT, &[&source_path.display()]))?
            .is_symlink()
        {
            return Err(pack_error!(
                "symlink is not supported: {}",
                source_path.display()
            ));
        }
        if source_path.is_dir() {
            fs::create_dir(&destination_path)
                .map_err(ctx(FAILED_TO_CREATE_2, &[&destination_path.display()]))?;
            copy_directory_recursive(&source_path, &destination_path)?;
        } else {
            copy_file(&source_path, &destination_path, &destination_path)?;
        }
    }
    Ok(())
}

fn copy_file(source: &Path, destination: &Path, context: &Path) -> Result<()> {
    let metadata = fs::metadata(source).map_err(ctx(FAILED_TO_INSPECT, &[&source.display()]))?;
    if !metadata.is_file() {
        return Err(pack_error!("not a regular file: {}", source.display()));
    }
    fs::copy(source, destination).map(|_| ()).map_err(ctx(
        FAILED_TO_COPY,
        &[&source.display(), &context.display()],
    ))
}

#[cfg(test)]
mod import_name_tests {
    #[test]
    fn filesystem_root_has_no_implicit_name() {
        assert!(
            super::default_pack_name(std::path::Path::new(std::path::MAIN_SEPARATOR_STR))
                .is_empty()
        );
    }
}

#[cfg(test)]
mod failure_regressions {
    use super::{
        PackErrorKind, copy_import, finish_import, pack_error, validate_manifest_defaults,
    };
    use crate::fs_fixture::temp_root;
    use std::collections::BTreeMap;
    use std::{error::Error, io};

    #[test]
    fn rollback_failure_retains_original_copy_cause() {
        let original = pack_error(PackErrorKind::Io, "copy operation").with_source(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "copy denied",
        ));
        let destination = std::path::Path::new("controlled-destination");
        let error = finish_import(Err(original), destination, || {
            Err(io::Error::other("cleanup denied"))
        })
        .unwrap_err();
        assert_eq!(crate::pack_error_kind(&error), Some(PackErrorKind::Io));
        let cause = error.source().expect("original import failure");
        assert!(cause.to_string().contains("copy operation"), "{cause}");
        assert!(cause.source().unwrap().to_string().contains("copy denied"));
        assert!(error.to_string().contains("cleanup denied"));
    }

    #[test]
    fn rollback_without_pack_detail_defaults_to_manifest_classification() {
        let original = sc_error::Error::uncoded(sc_composer::codes::CONFIG, "foreign failure");
        let destination = std::path::Path::new("partial-import");
        let error = finish_import(Err(original), destination, || {
            Err(io::Error::other("cleanup denied"))
        })
        .unwrap_err();
        assert_eq!(
            crate::pack_error_kind(&error),
            Some(crate::PackErrorKind::Manifest)
        );
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        assert!(
            error
                .to_string()
                .contains("failed to remove partial import")
        );
        assert!(
            error
                .source()
                .unwrap()
                .to_string()
                .contains("foreign failure")
        );
    }

    #[test]
    fn rollback_preserves_already_exists_code_and_original_hints() {
        let original_hints = sc_composer::RecoveryHints(vec![sc_composer::RecoveryHint::new(
            sc_composer::RecoveryHintKind::InspectPath {
                path: std::path::PathBuf::from("original-destination"),
            },
        )]);
        let original = sc_composer::codes::err_config_template_exists("original-destination")
            .with_detail(PackErrorKind::AlreadyExists)
            .with_detail(original_hints.clone());
        let destination = std::path::Path::new("partial-import");
        let error = finish_import(Err(original), destination, || {
            Err(io::Error::other("cleanup denied"))
        })
        .unwrap_err();

        assert_eq!(
            crate::pack_error_kind(&error),
            Some(PackErrorKind::AlreadyExists)
        );
        assert_eq!(
            error.code(),
            Some(sc_composer::codes::ERR_CONFIG_TEMPLATE_EXISTS)
        );
        assert_eq!(
            error.message(),
            "failed to remove partial import partial-import: cleanup denied"
        );
        assert_eq!(
            sc_composer::recovery_hints(&error),
            original_hints.0.as_slice()
        );
    }

    #[test]
    fn atomic_create_existing_destination_is_already_exists() {
        let root = temp_root("existing-pack-destination");
        let source = root.join("source.j2");
        let destination = root.join("existing");
        std::fs::write(&source, "hello").unwrap();
        std::fs::create_dir(&destination).unwrap();
        let error = copy_import(&source, &destination).unwrap_err();
        assert_eq!(
            crate::pack_error_kind(&error),
            Some(crate::PackErrorKind::AlreadyExists)
        );
        assert_eq!(
            error.code(),
            Some(sc_composer::codes::ERR_CONFIG_TEMPLATE_EXISTS)
        );
    }

    #[test]
    fn invalid_template_default_name_is_a_manifest_error() {
        let error = validate_manifest_defaults(BTreeMap::from([(
            "bad key".to_owned(),
            serde_json::Value::Null,
        )]))
        .unwrap_err();
        assert_eq!(
            crate::pack_error_kind(&error),
            Some(crate::PackErrorKind::Manifest)
        );
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
    }
}
