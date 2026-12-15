//! Read-only example discovery metadata and deterministic recovery suggestions.

use crate::messages::{FAILED_TO_READ, SAMPLE_VARS_JSON};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use crate::{PackError, Result};
use sc_composer::parse_template_document;

use crate::{TemplateMeta, TemplateStore};

#[derive(Debug)]
pub struct Example {
    pub meta: TemplateMeta,
    pub required_variables: Option<Vec<String>>,
    pub sample_vars: Option<PathBuf>,
    extensions: BTreeSet<String>,
}

/// Load example metadata and declared inputs.
///
/// # Errors
/// Returns an error when discovery or reading a source fails.
pub fn load_examples(store: &TemplateStore) -> Result<Vec<Example>> {
    store
        .list()?
        .into_iter()
        .map(|meta| {
            let source = fs::read_to_string(&meta.path).map_err(|error| {
                PackError::context(
                    error,
                    sc_composer::fill(FAILED_TO_READ, &[&meta.path.display()]),
                )
            })?;
            // Discovery still lists a malformed or schema-less template. Do not
            // claim that its required inputs are known to be empty.
            let required_variables = parse_template_document(&source).ok().and_then(|parsed| {
                parsed
                    .passes()
                    .iter()
                    .any(sc_composer::Frontmatter::has_variable_schema)
                    .then(|| {
                        parsed
                            .passes()
                            .iter()
                            .flat_map(sc_composer::Frontmatter::required_variables)
                            .map(|variable| variable.as_str().to_owned())
                            .collect::<BTreeSet<_>>()
                            .into_iter()
                            .collect()
                    })
            });
            let sample = store
                .source_dir
                .join(sc_composer::fill(SAMPLE_VARS_JSON, &[&meta.name]));
            let filename = meta.path.file_name().unwrap_or_default().to_string_lossy();
            let extensions = template_extensions(&format!("{filename}\n{source}"));
            Ok(Example {
                meta,
                required_variables,
                extensions,
                sample_vars: sample.is_file().then_some(sample),
            })
        })
        .collect()
}

fn template_extensions(source: &str) -> BTreeSet<String> {
    source
        .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '.' | '_' | '-'))
        .filter_map(|token| {
            if !sc_composer::is_j2_template(std::path::Path::new(token)) {
                return None;
            }
            let token = token.get(..token.len().checked_sub(3)?)?;
            let (_, extension) = token.rsplit_once('.')?;
            (!extension.is_empty()).then(|| extension.to_ascii_lowercase())
        })
        .collect()
}

/// Exact extension matches win, then small edit distance; names break ties.
#[must_use]
pub(crate) fn nearest_example<'a>(name: &str, packs: &'a [Example]) -> Option<&'a str> {
    let lower = name.to_ascii_lowercase();
    let query = lower
        .trim_start_matches('.')
        .strip_suffix(".j2")
        .unwrap_or(lower.trim_start_matches('.'));
    if query.is_empty() {
        return None;
    }
    let limit = if query.chars().count() < 4 { 1 } else { 2 };
    packs
        .iter()
        .filter_map(|pack| {
            let score = std::iter::once(pack.meta.name.to_ascii_lowercase())
                .chain(pack.extensions.iter().cloned())
                .map(|candidate| strsim::levenshtein(query, &candidate))
                .filter(|&score| score <= limit)
                .min()?;
            Some((score, pack.meta.name.as_str()))
        })
        .min()
        .map(|(_, name)| name)
}

/// Suggest the closest available example name.
///
/// # Errors
/// Returns the same discovery or read failure as listing examples.
pub fn suggest(store: &TemplateStore, name: &str) -> Result<Option<String>> {
    let examples = load_examples(store)?;
    Ok(nearest_example(name, &examples).map(str::to_owned))
}
