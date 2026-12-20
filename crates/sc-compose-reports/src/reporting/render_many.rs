use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use glob::{Pattern, glob};
use sc_composer::{LoadedTemplateRequest, RenderedArtifact, render_loaded_template};
use serde::Serialize;
use serde_json::Value;

use crate::ReportsError;
use crate::messages::{
    RENDER_MANY_DUPLICATE, RENDER_MANY_ENTRY, RENDER_MANY_GLOB, RENDER_MANY_PATH, RENDER_MANY_ROOT,
    RENDER_MANY_SERIALIZE, RENDER_MANY_SOURCE, RENDER_MANY_TEMPLATE, RENDER_MANY_WALK,
};
use crate::path_utils::{is_normalized_relative_path, to_forward_slash, to_forward_slash_all};
use crate::reporting::report_context::context_from_source_entry;
use crate::reporting::source_entry::SourceEntry;
use crate::reporting::templates::{
    ResolvedTemplate, render_context_map, resolve_template_family, resolve_template_selector,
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

fn resolve_template(
    root: &Path,
    template: Option<&TemplateChoice>,
) -> Result<ResolvedTemplate, ReportsError> {
    match template {
        Some(TemplateChoice::Selector(selector)) => resolve_template_selector(root, selector),
        Some(TemplateChoice::Family(family)) => resolve_template_family(root, family),
        None => resolve_template_selector(root, ""),
    }
    .map_err(|source| crate::error::config(RENDER_MANY_TEMPLATE.to_owned(), source))
}

// This source-collection and render-many path is generic across text inputs.
// It is not Mermaid-specific and is intended to support Mermaid, SVG, Markdown,
// SQL, and other text assets that carry embedded metadata.
pub fn render_many(
    root: &Path,
    source_set: &SourceSetDefinition,
) -> Result<RenderManyResult, ReportsError> {
    if !is_normalized_relative_path(&source_set.output_dir) {
        return Err(crate::error::config(
            sc_error::fill(RENDER_MANY_PATH, &[&source_set.output_dir.display()]),
            sc_composer::codes::err_config_parse(
                "output directory must be a normalized relative path",
            ),
        ));
    }
    let resolved_template = resolve_template(root, source_set.template.as_ref())?;
    let mut discovered = discover_sources(root, source_set, &resolved_template.output_extension)?;
    discovered.sort_by(|left, right| left.record.source_path.cmp(&right.record.source_path));
    let manifest_path = source_set.output_dir.join("manifest.json");
    let mut outputs = BTreeSet::from([manifest_path.clone()]);
    for entry in &discovered {
        if !outputs.insert(entry.record.output_path.clone()) {
            return Err(sc_composer::codes::err_config_parse(sc_error::fill(
                RENDER_MANY_DUPLICATE,
                &[&entry.record.output_path.display()],
            )));
        }
    }

    let mut entries = Vec::with_capacity(discovered.len());
    let mut generated_outputs = Vec::with_capacity(discovered.len() + 1);

    for source_entry in discovered {
        let rendered = render_entry(&source_entry, &resolved_template).map_err(|source| {
            crate::error::config(
                sc_error::fill(
                    RENDER_MANY_SOURCE,
                    &[&to_forward_slash(&source_entry.record.source_path)],
                ),
                source,
            )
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
) -> Result<Vec<SourceEntry>, ReportsError> {
    let canonical_root = root.canonicalize().map_err(|source| {
        crate::error::config(sc_error::fill(RENDER_MANY_ROOT, &[&root.display()]), source)
    })?;
    let requested_glob = Path::new(&source_set.glob);
    let relative_glob = if requested_glob.is_absolute() {
        requested_glob
            .strip_prefix(&canonical_root)
            .or_else(|_| requested_glob.strip_prefix(root))
            .map_err(|source| {
                crate::error::config(
                    sc_error::fill(RENDER_MANY_GLOB, &[&source_set.glob]),
                    source,
                )
            })?
    } else {
        requested_glob
    };
    let pattern = format!(
        "{}/{}",
        Pattern::escape(&to_forward_slash(&canonical_root)),
        to_forward_slash(relative_glob)
    );
    let paths = glob(&pattern).map_err(|source| {
        crate::error::config(
            sc_error::fill(RENDER_MANY_GLOB, &[&source_set.glob]),
            source,
        )
    })?;

    let mut entries = Vec::new();
    for path in paths {
        let source_path = path.map_err(|source| {
            crate::error::config(
                sc_error::fill(RENDER_MANY_WALK, &[&source_set.glob]),
                source,
            )
        })?;
        let absolute_source = source_path.canonicalize().map_err(|source| {
            crate::error::config(
                sc_error::fill(RENDER_MANY_PATH, &[&source_path.display()]),
                source,
            )
        })?;
        let relative_source = absolute_source
            .strip_prefix(&canonical_root)
            .map_err(|source| {
                crate::error::config(
                    sc_error::fill(RENDER_MANY_PATH, &[&absolute_source.display()]),
                    source,
                )
            })?;
        let mut output_path = source_set.output_dir.join(relative_source);
        output_path.set_extension(output_extension);
        entries.push(
            SourceEntry::load(&absolute_source, relative_source, output_path)
                .map_err(|source| crate::error::config(RENDER_MANY_ENTRY.to_owned(), source))?,
        );
    }
    Ok(entries)
}

fn write_manifest(
    root: &Path,
    manifest_path: &Path,
    entries: &[RenderManyManifestEntry],
) -> Result<(), ReportsError> {
    let manifest_bytes = serde_json::to_vec_pretty(entries)
        .map_err(|source| crate::error::config(RENDER_MANY_SERIALIZE.to_owned(), source))?;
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
    use std::path::{Path, PathBuf};

    use super::{SourceSetDefinition, render_many};
    use crate::fs_fixture::{temp_root, write_file};

    #[test]
    fn report_error_chain_shows_each_typed_cause_once() {
        use std::error::Error;

        fn source_count<T: Error + 'static>(error: &dyn Error) -> usize {
            let mut count = 0;
            let mut current = error.source();
            while let Some(source) = current {
                count += usize::from(source.is::<T>());
                current = source.source();
            }
            count
        }

        let root = temp_root("cause-chain-once");
        let invalid_glob = super::discover_sources(
            &root,
            &SourceSetDefinition {
                glob: "[".to_owned(),
                template: None,
                output_dir: PathBuf::from("out"),
            },
            "html",
        )
        .unwrap_err();
        let missing_root = super::discover_sources(
            &root.join("missing"),
            &SourceSetDefinition {
                glob: "*.txt".to_owned(),
                template: None,
                output_dir: PathBuf::from("out"),
            },
            "html",
        )
        .unwrap_err();
        let broken_spec = root.join("broken.toml");
        write_file(&broken_spec, "[spec");
        let invalid_metadata = crate::reporting::source_entry::SourceEntry::load(
            &broken_spec,
            Path::new("broken.toml"),
            PathBuf::from("out/broken.html"),
        )
        .unwrap_err();
        assert_eq!(source_count::<glob::PatternError>(&invalid_glob), 1);
        assert_eq!(source_count::<std::io::Error>(&missing_root), 1);
        assert_eq!(source_count::<toml::de::Error>(&invalid_metadata), 1);
        assert_eq!(invalid_glob.to_string(), "invalid source glob '['");
        assert!(
            missing_root
                .to_string()
                .starts_with("failed to canonicalize render-many workspace root ")
        );
        assert_eq!(
            invalid_metadata.to_string(),
            "invalid metadata in broken.toml"
        );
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
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        assert_eq!(error.class(), sc_composer::codes::CONFIG);
        assert_eq!(error.to_string(), "invalid source glob '['");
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
        assert!(source.is::<sc_error::Error>());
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
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        assert_eq!(error.class(), sc_composer::codes::CONFIG);
        assert_eq!(
            error.to_string(),
            format!(
                "failed to canonicalize render-many workspace root {}",
                root.join("absent").display()
            )
        );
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

        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        assert_eq!(error.class(), sc_composer::codes::CONFIG);
        assert_eq!(error.to_string(), "failed to resolve render-many template");
        assert!(std::error::Error::source(&error).is_some());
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

        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        assert_eq!(error.class(), sc_composer::codes::CONFIG);
        assert_eq!(
            error.to_string(),
            "failed to render source entry docs/b.txt"
        );
        assert!(std::error::Error::source(&error).is_some());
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
        fn assert_source_contains(error: &sc_error::Error, expected: &str) {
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

        fn assert_io_source(error: &sc_error::Error) {
            use std::error::Error;

            let mut current = error.source();
            while let Some(source) = current {
                if source.is::<std::io::Error>() {
                    return;
                }
                current = source.source();
            }
            panic!("no std::io::Error in the cause chain of {error:?}");
        }

        let output_root = temp_root("render-many-output-write-failure");
        write_file(&output_root.join("template.html.j2"), "{{ body }}");
        write_file(&output_root.join("docs/input.txt"), "body\n");
        fs::write(output_root.join("reports"), "blocked").unwrap();
        let mut output_request = request("template.html.j2");
        output_request.glob = "docs/*.txt".to_owned();
        let output_error = render_many(&output_root, &output_request).unwrap_err();
        assert_eq!(
            output_error.code(),
            Some(sc_composer::codes::ERR_RENDER_WRITE)
        );
        assert_io_source(&output_error);

        let manifest_root = temp_root("render-many-manifest-write-failure");
        write_file(&manifest_root.join("template.html.j2"), "{{ body }}");
        write_file(&manifest_root.join("docs/input.txt"), "body\n");
        let mut manifest_request = request("template.html.j2");
        manifest_request.glob = "docs/*.txt".to_owned();
        fs::create_dir_all(
            manifest_root
                .join(&manifest_request.output_dir)
                .join("manifest.json"),
        )
        .unwrap();
        let manifest_error = render_many(&manifest_root, &manifest_request).unwrap_err();
        assert_eq!(
            manifest_error.code(),
            Some(sc_composer::codes::ERR_RENDER_WRITE)
        );
        assert_io_source(&manifest_error);

        let metadata_root = temp_root("render-many-metadata-error");
        write_file(&metadata_root.join("template.html.j2"), "{{ body }}");
        write_file(&metadata_root.join("docs/input.toml"), "[spec");
        let mut metadata_request = request("template.html.j2");
        metadata_request.glob = "docs/*.toml".to_owned();
        let metadata_error = render_many(&metadata_root, &metadata_request).unwrap_err();
        assert_eq!(
            metadata_error.code(),
            Some(sc_composer::codes::ERR_CONFIG_PARSE)
        );
        assert_eq!(
            metadata_error.to_string(),
            "failed to load render-many source entry"
        );
        assert_source_contains(
            &metadata_error,
            &format!(
                "invalid metadata in {}",
                Path::new("docs").join("input.toml").display()
            ),
        );

        let template_root = temp_root("render-many-template-error");
        let mut template_request = request("");
        template_request.glob = "docs/*.txt".to_owned();
        let template_error = render_many(&template_root, &template_request).unwrap_err();
        assert_eq!(
            template_error.code(),
            Some(sc_composer::codes::ERR_CONFIG_PARSE)
        );
        assert_eq!(
            template_error.to_string(),
            "failed to resolve render-many template"
        );
        assert_source_contains(&template_error, "template selector must not be empty");

        let serialize_error = crate::error::config(
            crate::messages::RENDER_MANY_SERIALIZE.to_owned(),
            serde_json::from_str::<serde_json::Value>("{").unwrap_err(),
        );
        assert_source_contains(&serialize_error, "EOF while parsing");
    }
}
