use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use glob::{Pattern, glob};
use sc_composer::{LoadedTemplateRequest, RenderError, RenderedArtifact, render_loaded_template};
use serde::Serialize;
use serde_json::Value;

use crate::path_utils::{is_normalized_relative_path, to_forward_slash};
use crate::reporting::report_context::context_from_source_entry;
use crate::reporting::source_entry::{SourceEntry, SourceEntryError};
use crate::reporting::templates::{
    ResolvedTemplate, TemplateError, render_context_map, resolve_template_family,
    resolve_template_selector,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSetDefinition {
    pub glob: String,
    pub template: Option<TemplateChoice>,
    pub output_dir: PathBuf,
}

/// A report template selected by path/selector or catalog family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateChoice {
    Selector(String),
    Family(String),
}

pub use crate::reporting::source_entry::SourceEntryRecord as RenderManyManifestEntry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderManyResult {
    pub manifest_path: PathBuf,
    pub entries: Vec<RenderManyManifestEntry>,
    pub generated_outputs: Vec<PathBuf>,
}

impl Serialize for RenderManyResult {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut result = serializer.serialize_struct("RenderManyResult", 4)?;
        result.serialize_field("manifest_path", &to_forward_slash(&self.manifest_path))?;
        result.serialize_field("output_count", &self.generated_outputs.len())?;
        let paths: Vec<_> = self
            .generated_outputs
            .iter()
            .map(|path| to_forward_slash(path))
            .collect();
        result.serialize_field("generated_outputs", &paths)?;
        result.serialize_field("entries", &self.entries)?;
        result.end()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RenderManyError {
    #[error("invalid source glob '{glob}': {message}")]
    InvalidGlob { glob: String, message: String },
    #[error("failed to walk source glob '{glob}': {message}")]
    GlobWalk { glob: String, message: String },
    #[error("invalid render-many template path {}: {message}", path.display())]
    InvalidTemplatePath { path: PathBuf, message: String },
    #[error("multiple sources produce report output {}", path.display())]
    DuplicateOutput { path: PathBuf },
    #[error("failed to create render-many output dir {}", path.display())]
    CreateOutputDir {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Write(#[from] crate::path_utils::WriteError),
    #[error("failed to serialize render-many manifest")]
    SerializeManifest { source: serde_json::Error },
    #[error("failed to render source entry {}", to_forward_slash(source_path))]
    Render {
        source_path: PathBuf,
        source: Box<RenderError>,
    },
    #[error("failed to load render-many source entry")]
    SourceEntry(#[source] SourceEntryError),
    #[error("failed to resolve render-many template")]
    Template(#[source] Box<TemplateError>),
}

impl RenderManyError {
    pub(crate) fn is_write(&self) -> bool {
        matches!(self, Self::CreateOutputDir { .. } | Self::Write(_))
    }
}

fn resolve_template(
    root: &Path,
    template: Option<&TemplateChoice>,
) -> Result<ResolvedTemplate, RenderManyError> {
    let result = match template {
        Some(TemplateChoice::Selector(selector)) => resolve_template_selector(root, selector),
        Some(TemplateChoice::Family(family)) => resolve_template_family(root, family),
        None => Err(TemplateError::InvalidSelector(
            "template selector must not be empty".to_owned(),
        )),
    };
    result.map_err(Box::new).map_err(RenderManyError::Template)
}

// This source-collection and render-many path is generic across text inputs.
// It is not Mermaid-specific and is intended to support Mermaid, SVG, Markdown,
// SQL, and other text assets that carry embedded metadata.
pub fn render_many(
    root: &Path,
    source_set: &SourceSetDefinition,
) -> Result<RenderManyResult, RenderManyError> {
    if !is_normalized_relative_path(&source_set.output_dir) {
        return Err(RenderManyError::InvalidTemplatePath {
            path: source_set.output_dir.clone(),
            message: "output directory must be a normalized relative path".to_owned(),
        });
    }
    let resolved_template = resolve_template(root, source_set.template.as_ref())?;
    let mut discovered = discover_sources(root, source_set, &resolved_template.output_extension)?;
    discovered.sort_by(|left, right| left.record.source_path.cmp(&right.record.source_path));
    let mut outputs = BTreeSet::new();
    outputs.insert(source_set.output_dir.join("manifest.json"));
    for entry in &discovered {
        if !outputs.insert(entry.record.output_path.clone()) {
            return Err(RenderManyError::DuplicateOutput {
                path: entry.record.output_path.clone(),
            });
        }
    }
    let output_root = root.join(&source_set.output_dir);
    std::fs::create_dir_all(&output_root).map_err(|source| RenderManyError::CreateOutputDir {
        path: output_root.clone(),
        source,
    })?;

    let mut entries = Vec::with_capacity(discovered.len());
    let mut generated_outputs = Vec::with_capacity(discovered.len() + 1);

    for source_entry in discovered {
        let rendered = render_entry(&source_entry, &resolved_template).map_err(|source| {
            RenderManyError::Render {
                source_path: source_entry.record.source_path.clone(),
                source: Box::new(source),
            }
        })?;
        write_rendered_entry(root, &source_entry, &rendered)?;
        generated_outputs.push(source_entry.record.output_path.clone());
        entries.push(source_entry.record.clone());
    }

    let manifest_path = write_manifest(root, &source_set.output_dir, &entries)?;
    generated_outputs.push(manifest_path.clone());

    Ok(RenderManyResult {
        manifest_path,
        entries,
        generated_outputs,
    })
}

fn discover_sources(
    root: &Path,
    source_set: &SourceSetDefinition,
    output_extension: &str,
) -> Result<Vec<SourceEntry>, RenderManyError> {
    let canonical_root =
        root.canonicalize()
            .map_err(|error| RenderManyError::InvalidTemplatePath {
                path: root.to_path_buf(),
                message: error.to_string(),
            })?;
    let requested_glob = Path::new(&source_set.glob);
    let relative_glob = if requested_glob.is_absolute() {
        requested_glob
            .strip_prefix(&canonical_root)
            .or_else(|_| requested_glob.strip_prefix(root))
            .map_err(|error| RenderManyError::InvalidGlob {
                glob: source_set.glob.clone(),
                message: error.to_string(),
            })?
    } else {
        requested_glob
    };
    let pattern = format!(
        "{}/{}",
        Pattern::escape(&to_forward_slash(&canonical_root)),
        to_forward_slash(relative_glob)
    );
    let paths = glob(&pattern).map_err(|error| RenderManyError::InvalidGlob {
        glob: source_set.glob.clone(),
        message: error.to_string(),
    })?;

    let mut entries = Vec::new();
    for path in paths {
        let source_path = path.map_err(|error| RenderManyError::GlobWalk {
            glob: source_set.glob.clone(),
            message: error.to_string(),
        })?;
        let absolute_source =
            source_path
                .canonicalize()
                .map_err(|error| RenderManyError::InvalidTemplatePath {
                    path: source_path.clone(),
                    message: error.to_string(),
                })?;
        let relative_source = absolute_source
            .strip_prefix(&canonical_root)
            .map_err(|error| RenderManyError::InvalidTemplatePath {
                path: absolute_source.clone(),
                message: error.to_string(),
            })?;
        let output_path =
            derive_output_path(&source_set.output_dir, relative_source, output_extension);
        entries.push(
            SourceEntry::load(&absolute_source, relative_source, output_path)
                .map_err(RenderManyError::SourceEntry)?,
        );
    }
    Ok(entries)
}

fn write_rendered_entry(
    root: &Path,
    entry: &SourceEntry,
    rendered: &RenderedArtifact,
) -> Result<(), RenderManyError> {
    crate::path_utils::write_creating_parent(
        &root.join(&entry.record.output_path),
        rendered.rendered.as_bytes(),
    )
    .map_err(RenderManyError::Write)
}

fn write_manifest(
    root: &Path,
    output_dir: &Path,
    entries: &[RenderManyManifestEntry],
) -> Result<PathBuf, RenderManyError> {
    let manifest_path = output_dir.join("manifest.json");
    let manifest_bytes = serde_json::to_vec_pretty(entries)
        .map_err(|source| RenderManyError::SerializeManifest { source })?;
    crate::path_utils::write_creating_parent(&root.join(&manifest_path), &manifest_bytes)?;
    Ok(manifest_path)
}

fn derive_output_path(output_dir: &Path, source_path: &Path, extension: &str) -> PathBuf {
    let mut output_path = output_dir.join(source_path);
    output_path.set_extension(extension);
    output_path
}

fn render_entry(
    entry: &SourceEntry,
    template: &ResolvedTemplate,
) -> Result<RenderedArtifact, RenderError> {
    let context = if template.uses_report_context {
        render_context_map(&context_from_source_entry(entry))
    } else {
        let Value::Object(record) = serde_json::json!(entry.record) else {
            unreachable!("source entry record serializes as an object");
        };
        let mut context: BTreeMap<String, Value> = record.into_iter().collect();
        context.insert(
            "raw_source".to_owned(),
            Value::String(entry.raw_source.clone()),
        );
        context.insert("body".to_owned(), Value::String(entry.body.clone()));
        context
    };
    render_loaded_template(LoadedTemplateRequest {
        template_name: template.template_name.clone(),
        template_text: template.template_text.clone(),
        context,
        supporting_templates: template.supporting_templates.clone(),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{SourceSetDefinition, render_many};

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "sc-compose-render-many-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_file(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    fn request(template_selector: &str) -> SourceSetDefinition {
        SourceSetDefinition {
            glob: "docs/*.txt".to_owned(),
            template: Some(super::TemplateChoice::Selector(
                template_selector.to_owned(),
            )),
            output_dir: PathBuf::from("reports/latest/panels"),
        }
    }

    #[test]
    fn template_resolution_failure_does_not_create_output_root() {
        let root = temp_root("template-resolution-failure");
        write_file(
            &root.join("docs").join("a.txt"),
            "# title: Alpha\nalpha body\n",
        );

        let error = render_many(&root, &request("reports/templates/missing.html.j2")).unwrap_err();

        assert!(matches!(error, super::RenderManyError::Template(_)));
        assert!(!root.join("reports").join("latest").join("panels").exists());
    }

    #[test]
    fn render_failure_preserves_already_written_outputs() {
        let root = temp_root("partial-write-on-render-failure");
        write_file(
            &root.join("reports").join("templates").join("panel.html.j2"),
            "<article>{{ metadata.title }}|{% include metadata.partial %}|{{ body }}</article>\n",
        );
        write_file(
            &root.join("docs").join("a.txt"),
            "# title: Alpha\n# partial: base/report.html.j2\nalpha body\n",
        );
        write_file(
            &root.join("docs").join("b.txt"),
            "# title: Bravo\n# partial: missing/report.html.j2\nbravo body\n",
        );

        let error = render_many(&root, &request("reports/templates/panel.html.j2")).unwrap_err();

        assert!(matches!(error, super::RenderManyError::Render { .. }));
        let first_output = fs::read_to_string(
            root.join("reports")
                .join("latest")
                .join("panels")
                .join("docs")
                .join("a.html"),
        )
        .unwrap();
        assert!(first_output.contains("Alpha"));
        assert!(first_output.contains("alpha body"));
        assert!(
            !root
                .join("reports")
                .join("latest")
                .join("panels")
                .join("docs")
                .join("b.html")
                .exists()
        );
        assert!(
            !root
                .join("reports")
                .join("latest")
                .join("panels")
                .join("manifest.json")
                .exists()
        );
    }

    #[test]
    fn render_many_error_source_is_exposed_for_all_wrapped_variants() {
        use std::io;

        use crate::reporting::source_entry::SourceEntryError;
        use crate::reporting::templates::TemplateError;

        fn assert_source_contains(error: &super::RenderManyError, expected: &str) {
            use std::error::Error;

            let source = error.source().expect("wrapped error source");
            assert!(
                source.to_string().contains(expected),
                "source `{source}` did not contain `{expected}`"
            );
        }

        assert_source_contains(
            &super::RenderManyError::CreateOutputDir {
                path: PathBuf::from("reports"),
                source: io::Error::other("create output dir failed"),
            },
            "create output dir failed",
        );
        assert_source_contains(
            &super::RenderManyError::Write(crate::path_utils::WriteError {
                path: PathBuf::from("reports/panel.html"),
                source: io::Error::other("write output failed"),
            }),
            "write output failed",
        );
        assert_source_contains(
            &super::RenderManyError::Write(crate::path_utils::WriteError {
                path: PathBuf::from("reports/manifest.json"),
                source: io::Error::other("write manifest failed"),
            }),
            "write manifest failed",
        );
        assert_source_contains(
            &super::RenderManyError::SerializeManifest {
                source: serde_json::from_str::<serde_json::Value>("{").unwrap_err(),
            },
            "EOF while parsing",
        );
        assert_source_contains(
            &super::RenderManyError::SourceEntry(SourceEntryError::InvalidMetadata {
                path: PathBuf::from("docs/input.txt"),
                message: "metadata failed".to_owned(),
            }),
            "metadata failed",
        );
        assert_source_contains(
            &super::RenderManyError::Template(Box::new(TemplateError::InvalidSelector(
                "selector failed".to_owned(),
            ))),
            "selector failed",
        );
    }
}
