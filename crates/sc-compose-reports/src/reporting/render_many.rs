use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use glob::{Pattern, glob};
use sc_composer::{LoadedTemplateRequest, RenderedArtifact, render_loaded_template};
use serde::Serialize;
use serde_json::Value;

use crate::path_utils::{is_normalized_relative_path, to_forward_slash, to_forward_slash_all};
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
        let paths = to_forward_slash_all(&self.generated_outputs);
        result.serialize_field("generated_outputs", &paths)?;
        result.serialize_field("entries", &self.entries)?;
        result.end()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RenderManyError {
    #[error("invalid source glob '{glob}'")]
    InvalidGlob {
        glob: String,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("failed to walk source glob '{glob}'")]
    GlobWalk {
        glob: String,
        source: glob::GlobError,
    },
    #[error("invalid render-many path {}", path.display())]
    InvalidPath {
        path: PathBuf,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("failed to canonicalize render-many workspace root {}", path.display())]
    Root {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("multiple sources produce report output {}", path.display())]
    DuplicateOutput { path: PathBuf },
    #[error(transparent)]
    Write(#[from] crate::path_utils::WriteError),
    #[error("failed to serialize render-many manifest")]
    SerializeManifest { source: serde_json::Error },
    #[error("failed to render source entry {}", to_forward_slash(source_path))]
    Render {
        source_path: PathBuf,
        source: Box<sc_error::Error>,
    },
    #[error("failed to load render-many source entry")]
    SourceEntry(#[source] SourceEntryError),
    #[error("failed to resolve render-many template")]
    Template(#[source] Box<TemplateError>),
}

impl RenderManyError {
    pub(crate) fn into_write(self) -> Result<(String, std::io::Error), Self> {
        let text = self.to_string();
        match self {
            Self::Write(error) => Ok((text, error.source)),
            other => Err(other),
        }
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
        return Err(RenderManyError::InvalidPath {
            path: source_set.output_dir.clone(),
            source: "output directory must be a normalized relative path".into(),
        });
    }
    let resolved_template = resolve_template(root, source_set.template.as_ref())?;
    let mut discovered = discover_sources(root, source_set, &resolved_template.output_extension)?;
    discovered.sort_by(|left, right| left.record.source_path.cmp(&right.record.source_path));
    let manifest_path = source_set.output_dir.join("manifest.json");
    let mut outputs = BTreeSet::from([manifest_path.clone()]);
    for entry in &discovered {
        if !outputs.insert(entry.record.output_path.clone()) {
            return Err(RenderManyError::DuplicateOutput {
                path: entry.record.output_path.clone(),
            });
        }
    }

    let mut entries = Vec::with_capacity(discovered.len());
    let mut generated_outputs = Vec::with_capacity(discovered.len() + 1);

    for source_entry in discovered {
        let rendered = render_entry(&source_entry, &resolved_template).map_err(|source| {
            RenderManyError::Render {
                source_path: source_entry.record.source_path.clone(),
                source: Box::new(source),
            }
        })?;
        crate::path_utils::write_creating_parent(
            &root.join(&source_entry.record.output_path),
            rendered.rendered.as_bytes(),
        )?;
        generated_outputs.push(source_entry.record.output_path.clone());
        entries.push(source_entry.record.clone());
    }

    write_manifest(root, &manifest_path, &entries)?;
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
    let canonical_root = root.canonicalize().map_err(|error| RenderManyError::Root {
        path: root.to_path_buf(),
        source: error,
    })?;
    let requested_glob = Path::new(&source_set.glob);
    let relative_glob = if requested_glob.is_absolute() {
        requested_glob
            .strip_prefix(&canonical_root)
            .or_else(|_| requested_glob.strip_prefix(root))
            .map_err(|error| RenderManyError::InvalidGlob {
                glob: source_set.glob.clone(),
                source: error.into(),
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
        source: error.into(),
    })?;

    let mut entries = Vec::new();
    for path in paths {
        let source_path = path.map_err(|error| RenderManyError::GlobWalk {
            glob: source_set.glob.clone(),
            source: error,
        })?;
        let absolute_source =
            source_path
                .canonicalize()
                .map_err(|error| RenderManyError::InvalidPath {
                    path: source_path.clone(),
                    source: error.into(),
                })?;
        let relative_source = absolute_source
            .strip_prefix(&canonical_root)
            .map_err(|error| RenderManyError::InvalidPath {
                path: absolute_source.clone(),
                source: error.into(),
            })?;
        let mut output_path = source_set.output_dir.join(relative_source);
        output_path.set_extension(output_extension);
        entries.push(
            SourceEntry::load(&absolute_source, relative_source, output_path)
                .map_err(RenderManyError::SourceEntry)?,
        );
    }
    Ok(entries)
}

fn write_manifest(
    root: &Path,
    manifest_path: &Path,
    entries: &[RenderManyManifestEntry],
) -> Result<(), RenderManyError> {
    let manifest_bytes = serde_json::to_vec_pretty(entries)
        .map_err(|source| RenderManyError::SerializeManifest { source })?;
    crate::path_utils::write_creating_parent(&root.join(manifest_path), &manifest_bytes)?;
    Ok(())
}

fn render_entry(
    entry: &SourceEntry,
    template: &ResolvedTemplate,
) -> Result<RenderedArtifact, sc_error::Error> {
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
    use std::path::PathBuf;

    use super::{SourceSetDefinition, render_many};
    use crate::fs_fixture::{temp_root, write_file};

    #[test]
    fn report_error_chain_shows_each_typed_cause_once() {
        use std::error::Error;
        let pattern = glob::Pattern::new("[").unwrap_err();
        let pattern_message = pattern.to_string();
        let cases: Vec<(Box<dyn Error>, String)> = vec![
            (
                Box::new(super::RenderManyError::InvalidGlob {
                    glob: "[".to_owned(),
                    source: Box::new(pattern),
                }),
                pattern_message,
            ),
            (
                Box::new(super::RenderManyError::Root {
                    path: PathBuf::from("workspace"),
                    source: std::io::Error::other("controlled root cause"),
                }),
                "controlled root cause".to_owned(),
            ),
            (
                Box::new(
                    crate::reporting::source_entry::SourceEntryError::InvalidMetadata {
                        path: PathBuf::from("source"),
                        source: std::io::Error::other("controlled metadata cause").into(),
                    },
                ),
                "controlled metadata cause".to_owned(),
            ),
        ];
        for (error, cause) in cases {
            let mut chain = Vec::new();
            let mut current = Some(error.as_ref());
            while let Some(error) = current {
                chain.push(error.to_string());
                current = error.source();
            }
            assert_eq!(
                chain.join("\n").matches(cause.as_str()).count(),
                1,
                "{chain:?}"
            );
        }
    }

    #[test]
    fn invalid_glob_preserves_its_typed_pattern_error_source() {
        use std::error::Error;
        let root = temp_root("typed-glob-source");
        let source_set = SourceSetDefinition {
            glob: "[".to_owned(),
            template: None,
            output_dir: PathBuf::from("out"),
        };
        let error = super::discover_sources(&root, &source_set, "html").unwrap_err();
        assert!(matches!(error, super::RenderManyError::InvalidGlob { .. }));
        assert!(
            error
                .source()
                .and_then(|cause| cause.downcast_ref::<glob::PatternError>())
                .is_some()
        );
    }

    #[test]
    fn public_render_many_keeps_glob_cause_and_config_code() {
        use std::error::Error;
        let root = temp_root("public-typed-glob-source");
        write_file(&root.join("template.html.j2"), "{{ body }}");
        let mut request = request("template.html.j2");
        request.glob = "[".to_owned();
        let error = crate::report_render_many(&root, &request).unwrap_err();
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        let source = error.source().expect("whole render-many source");
        let source = source
            .downcast_ref::<super::RenderManyError>()
            .expect("typed render-many source");
        assert!(
            source
                .source()
                .and_then(|cause| cause.downcast_ref::<glob::PatternError>())
                .is_some()
        );
    }

    #[test]
    fn missing_workspace_root_retains_its_typed_io_cause() {
        use std::error::Error;
        let root = temp_root("missing-render-many-root");
        let error =
            super::discover_sources(&root.join("absent"), &request("template.html.j2"), "html")
                .unwrap_err();
        assert!(matches!(error, super::RenderManyError::Root { .. }));
        assert_eq!(
            error
                .source()
                .unwrap()
                .downcast_ref::<std::io::Error>()
                .unwrap()
                .kind(),
            std::io::ErrorKind::NotFound
        );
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
            let mut messages = vec![source.to_string()];
            let mut current = source.source();
            while let Some(source) = current {
                messages.push(source.to_string());
                current = source.source();
            }
            assert!(
                messages.join("\n").contains(expected),
                "source chain {messages:?} did not contain {expected}"
            );
        }

        assert_source_contains(
            &super::RenderManyError::Write(crate::path_utils::WriteError {
                path: PathBuf::from("reports"),
                source: io::Error::other("create output dir failed"),
            }),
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
                source: io::Error::other("metadata failed").into(),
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
