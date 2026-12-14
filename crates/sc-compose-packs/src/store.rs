use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{PackError, PackErrorKind, Result};

macro_rules! pack_error { ($($arg:tt)*) => { PackError::Message(format!($($arg)*)) }; }
use sc_composer::{InputValue, VariableName, is_j2_template};
use serde::Deserialize;

const TEMPLATE_ROOT_README: &str = "# sc-compose templates\n\n\
Add one directory per user template under this root.\n\
\n\
- `sc-compose templates list` discovers template directory names here.\n\
- `sc-compose templates <name>` renders the single root-level `*.j2` file in the pack.\n\
- `sc-compose templates add <src> [name]` imports a file or directory as one pack.\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StoreKind {
    Examples,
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

#[derive(Debug, thiserror::Error)]
pub enum AddError {
    #[error("template pack already exists at {}", destination.display())]
    AlreadyExists { destination: PathBuf },
    #[error(transparent)]
    Other(#[from] PackError),
}

impl AddError {
    /// Convert an import error to the shared classified error.
    #[must_use]
    pub fn into_pack_error(self) -> PackError {
        match self {
            Self::AlreadyExists { destination } => PackError::AlreadyExists { destination },
            Self::Other(error) => error,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum GetTemplateError {
    #[error(transparent)]
    Parse(PackError),
    #[error(transparent)]
    NotRenderable(PackError),
}

#[derive(Debug, Default, Deserialize)]
struct TemplateManifest {
    description: Option<String>,
    version: Option<String>,
    #[serde(default)]
    input_defaults: BTreeMap<String, serde_json::Value>,
}

impl TemplateStore {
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

    fn ensure_templates_root(&self) -> Result<()> {
        fs::create_dir_all(&self.source_dir).map_err(|error| {
            PackError::context(
                error,
                format!(
                    "failed to create user template root {}",
                    self.source_dir.display()
                ),
            )
        })?;
        let readme = self.source_dir.join("README.md");
        if !readme.exists() {
            fs::write(&readme, TEMPLATE_ROOT_README).map_err(|error| {
                PackError::context(error, format!("failed to write {}", readme.display()))
            })?;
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
        if self.kind != StoreKind::Examples {
            return Err(pack_error!(
                "TemplateStore::get_example requires an examples store"
            ));
        }
        if optional_metadata(&self.source_dir)?.is_none() {
            return Ok(None);
        }

        let entries = self.discover_example_entries()?;
        match entries.get(name).map(Vec::as_slice) {
            None => Ok(None),
            Some([path]) => {
                let file_name = path.file_name().ok_or_else(|| {
                    pack_error!("missing example filename for {}", path.display())
                })?;
                Ok(Some(TemplatePack {
                    root: self.source_dir.clone(),
                    template_path: PathBuf::from(file_name),
                    input_defaults: BTreeMap::default(),
                }))
            }
            Some(paths) => Err(example_name_collision_error(name, paths)),
        }
    }

    /// Find a named template and its entry point.
    ///
    /// # Errors
    /// Returns a parse error or a not-renderable error when the pack is invalid.
    pub fn get_template(
        &self,
        name: &str,
    ) -> std::result::Result<Option<TemplatePack>, GetTemplateError> {
        if self.kind != StoreKind::Templates {
            return Err(GetTemplateError::Parse(pack_error!(
                "TemplateStore::get_template requires a templates store"
            )));
        }
        validate_pack_name(name).map_err(GetTemplateError::Parse)?;
        self.find_template_dir(name)
            .map_err(GetTemplateError::Parse)?
            .map(|path| load_template_pack(&path))
            .transpose()
    }

    /// Import a template pack from a file or directory.
    ///
    /// # Errors
    /// Returns an error for an existing destination or a failed import.
    pub fn add(
        &self,
        source: &Path,
        requested_name: Option<&str>,
    ) -> std::result::Result<TemplateAddResult, AddError> {
        if self.kind != StoreKind::Templates {
            return Err(AddError::Other(pack_error!(
                "TemplateStore::add requires a templates store"
            )));
        }
        self.ensure_templates_root().map_err(AddError::Other)?;

        if fs::symlink_metadata(source)
            .map_err(|error| {
                AddError::Other(PackError::context(
                    error,
                    format!("failed to inspect {}", source.display()),
                ))
            })?
            .file_type()
            .is_symlink()
            && source.is_dir()
        {
            return Err(AddError::Other(pack_error!(
                "directory symlink is not supported: {}",
                source.display()
            )));
        }

        let source = fs::canonicalize(source)
            .map_err(|error| {
                PackError::context(
                    error,
                    format!("failed to resolve template source {}", source.display()),
                )
            })
            .map_err(AddError::Other)?;
        let pack_name = if let Some(name) = requested_name {
            name.to_owned()
        } else {
            let name = default_pack_name(&source);
            if name.is_empty() {
                return Err(AddError::Other(pack_error!(
                    "source has no usable name; pass an explicit name"
                )));
            }
            name
        };
        validate_pack_name(&pack_name).map_err(AddError::Other)?;
        let destination = self.source_dir.join(&pack_name);
        let root = fs::canonicalize(&self.source_dir)
            .map_err(|error| {
                PackError::context(
                    error,
                    format!("failed to resolve {}", self.source_dir.display()),
                )
            })
            .map_err(AddError::Other)?;
        if source.is_dir() && root.join(&pack_name).starts_with(&source) {
            return Err(AddError::Other(pack_error!(
                "destination must be outside the source directory"
            )));
        }

        copy_import(&source, &destination).map_err(|error| match error {
            PackError::AlreadyExists { destination } => AddError::AlreadyExists { destination },
            other => AddError::Other(other),
        })?;

        Ok(TemplateAddResult {
            name: pack_name,
            source,
            destination,
            changed: true,
        })
    }

    fn list_examples(&self) -> Result<Vec<TemplateMeta>> {
        let entries = self.discover_example_entries()?;
        let mut packs = Vec::new();
        for (name, paths) in entries {
            match paths.as_slice() {
                [path] => packs.push(TemplateMeta {
                    name,
                    path: path.clone(),
                    description: None,
                    version: None,
                }),
                _ => return Err(example_name_collision_error(&name, &paths)),
            }
        }
        Ok(packs)
    }

    fn discover_example_entries(&self) -> Result<BTreeMap<String, Vec<PathBuf>>> {
        let mut entries = BTreeMap::<String, Vec<PathBuf>>::new();
        for entry in read_directory(&self.source_dir)? {
            let entry = entry?;
            let path = entry.path();
            if !optional_metadata(&path)?.is_some_and(|metadata| metadata.is_file())
                || !is_j2_template(&path)
            {
                continue;
            }
            if let Some(name) = example_name_for_path(&path) {
                entries.entry(name).or_default().push(path);
            }
        }
        for (name, paths) in &entries {
            if paths.len() > 1 {
                return Err(example_name_collision_error(name, paths));
            }
        }
        Ok(entries)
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

    fn find_template_dir(&self, name: &str) -> Result<Option<PathBuf>> {
        let candidate = self.source_dir.join(name);
        Ok(optional_metadata(&candidate)?
            .is_some_and(|metadata| metadata.is_dir())
            .then_some(candidate))
    }
}

fn optional_metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(PackError::context(
            error,
            format!("failed to inspect {}", path.display()),
        )),
    }
}

fn read_directory(path: &Path) -> Result<impl Iterator<Item = Result<fs::DirEntry>> + '_> {
    let entries = fs::read_dir(path)
        .map_err(|error| PackError::context(error, format!("failed to read {}", path.display())))?;
    Ok(entries.map(|entry| {
        entry.map_err(|error| {
            PackError::context(error, format!("failed to enumerate {}", path.display()))
        })
    }))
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

fn load_template_pack(path: &Path) -> std::result::Result<TemplatePack, GetTemplateError> {
    let manifest = load_manifest(path).map_err(GetTemplateError::Parse)?;
    let input_defaults =
        validate_manifest_defaults(manifest.input_defaults).map_err(GetTemplateError::Parse)?;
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

fn example_name_collision_error(name: &str, paths: &[PathBuf]) -> PackError {
    PackError::Classified {
        kind: PackErrorKind::Collision,
        message: format!(
            "example pack name `{name}` is ambiguous between {}",
            paths
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn load_manifest(path: &Path) -> Result<TemplateManifest> {
    let manifest_path = path.join("template.json");
    let contents = match fs::read_to_string(&manifest_path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(TemplateManifest::default());
        }
        Err(error) => {
            return Err(PackError::context(
                error,
                format!("failed to read {}", manifest_path.display()),
            ));
        }
    };
    serde_json::from_str::<TemplateManifest>(&contents).map_err(|error| {
        PackError::context(
            error,
            format!("failed to parse {}", manifest_path.display()),
        )
    })
}

fn validate_manifest_defaults(
    input_defaults: BTreeMap<String, serde_json::Value>,
) -> Result<BTreeMap<VariableName, InputValue>> {
    let mut values = BTreeMap::default();
    for (key, value) in input_defaults {
        values.insert(
            VariableName::new(key.clone()).map_err(|error| {
                pack_error!("invalid template.json input_defaults key `{key}`: {error}")
            })?,
            value,
        );
    }
    Ok(values)
}

fn resolve_template_entrypoint(path: &Path) -> std::result::Result<PathBuf, GetTemplateError> {
    let mut templates = Vec::new();
    for entry in read_directory(path).map_err(GetTemplateError::Parse)? {
        let entry = entry.map_err(GetTemplateError::Parse)?;
        let entry_path = entry.path();
        if optional_metadata(&entry_path)
            .map_err(GetTemplateError::Parse)?
            .is_some_and(|metadata| metadata.is_file())
            && is_j2_template(&entry_path)
        {
            templates.push(
                entry_path
                    .file_name()
                    .map(PathBuf::from)
                    .ok_or_else(|| pack_error!("missing template filename in {}", path.display()))
                    .map_err(GetTemplateError::Parse)?,
            );
        }
    }

    match templates.len() {
        1 => Ok(templates.remove(0)),
        count => Err(GetTemplateError::NotRenderable(PackError::TemplateCount {
            path: path.to_path_buf(),
            count,
        })),
    }
}

fn copy_import(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir(destination).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            PackError::AlreadyExists {
                destination: destination.to_path_buf(),
            }
        } else {
            PackError::context(error, format!("failed to create {}", destination.display()))
        }
    })?;
    let result = if source.is_dir() {
        copy_directory_recursive(source, destination)
    } else {
        source
            .file_name()
            .ok_or_else(|| pack_error!("missing source filename for {}", source.display()))
            .and_then(|name| {
                fs::copy(source, destination.join(name))
                    .map(|_| ())
                    .map_err(|error| {
                        PackError::context(
                            error,
                            format!(
                                "failed to copy {} into {}",
                                source.display(),
                                destination.display()
                            ),
                        )
                    })
            })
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
            return Err(PackError::Rollback {
                path: destination.to_path_buf(),
                source: Box::new(error),
                cleanup,
            });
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
            .map_err(|error| {
                PackError::context(
                    error,
                    format!("failed to inspect {}", source_path.display()),
                )
            })?
            .is_symlink()
            && source_path.is_dir()
        {
            return Err(pack_error!(
                "directory symlink is not supported: {}",
                source_path.display()
            ));
        }
        if source_path.is_dir() {
            fs::create_dir(&destination_path).map_err(|error| {
                PackError::context(
                    error,
                    format!("failed to create {}", destination_path.display()),
                )
            })?;
            copy_directory_recursive(&source_path, &destination_path)?;
        } else {
            fs::copy(&source_path, &destination_path).map_err(|error| {
                PackError::context(
                    error,
                    format!(
                        "failed to copy {} into {}",
                        source_path.display(),
                        destination_path.display()
                    ),
                )
            })?;
        }
    }
    Ok(())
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
    use super::{PackError, copy_import, finish_import};
    use std::{error::Error, io};

    #[test]
    fn rollback_failure_retains_original_copy_cause() {
        let original = PackError::context(
            io::Error::new(io::ErrorKind::PermissionDenied, "copy denied"),
            "copy operation".into(),
        );
        let destination = std::path::Path::new("controlled-destination");
        let error = finish_import(Err(original), destination, || {
            Err(io::Error::other("cleanup denied"))
        })
        .unwrap_err();
        let cause = error.source().expect("original import failure");
        assert!(cause.to_string().contains("copy operation"), "{cause}");
        assert!(cause.source().unwrap().to_string().contains("copy denied"));
        assert!(error.to_string().contains("cleanup denied"));
    }

    #[test]
    fn atomic_create_existing_destination_is_already_exists() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source.j2");
        let destination = root.path().join("existing");
        std::fs::write(&source, "hello").unwrap();
        std::fs::create_dir(&destination).unwrap();
        let error = copy_import(&source, &destination).unwrap_err();
        assert_eq!(error.kind(), crate::PackErrorKind::AlreadyExists);
        assert_eq!(
            error.code(),
            sc_composer::DiagnosticCode::ErrConfigTemplateExists
        );
    }
}
