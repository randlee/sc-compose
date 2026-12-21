use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::messages::SOURCE_ENTRY_METADATA;
use crate::reporting::mermaid::render_mermaid;
use crate::reporting::spec::parse_report_spec;

type ParsedMetadata = (BTreeMap<String, Value>, Option<Vec<String>>, String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceEntry {
    pub record: SourceEntryRecord,
    pub raw_source: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceEntryRecord {
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub source_path: PathBuf,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub output_path: PathBuf,
    pub metadata: BTreeMap<String, Value>,
    pub sets: Option<Vec<String>>,
}

fn invalid_metadata<E: Into<Box<dyn std::error::Error + Send + Sync>>>(
    path: &Path,
) -> impl Fn(E) -> crate::ReportsError + '_ {
    move |source| {
        crate::error::config_parse(
            path,
            sc_error::fill(SOURCE_ENTRY_METADATA, &[&path.display()]),
        )
        .with_source(source)
    }
}

impl SourceEntry {
    pub fn load(
        absolute_source_path: &Path,
        source_path: &Path,
        output_path: PathBuf,
    ) -> Result<Self, crate::ReportsError> {
        let raw_source = std::fs::read_to_string(absolute_source_path)
            .map_err(|source| sc_error::Error::io(absolute_source_path, source))?;
        let (metadata, sets, body) = parse_metadata(source_path, &raw_source)
            .map_err(|error| error.with_field("path", absolute_source_path))?;

        Ok(Self {
            record: SourceEntryRecord {
                source_path: source_path.to_path_buf(),
                output_path,
                metadata,
                sets,
            },
            raw_source,
            body,
        })
    }
}

fn parse_metadata(
    source_path: &Path,
    raw_source: &str,
) -> Result<ParsedMetadata, crate::ReportsError> {
    if source_path.extension().and_then(|value| value.to_str()) == Some("toml")
        && let Some(spec) = parse_report_spec(raw_source).map_err(invalid_metadata(source_path))?
    {
        let metadata = spec.report_metadata().map_err(|error| {
            crate::error::classify(
                error,
                &sc_error::fill(SOURCE_ENTRY_METADATA, &[&source_path.display()]),
            )
        })?;
        let body = render_mermaid(&spec).map_err(|error| {
            crate::error::classify(
                error,
                &sc_error::fill(SOURCE_ENTRY_METADATA, &[&source_path.display()]),
            )
        })?;
        return Ok((metadata, spec.sets(), body));
    }
    if let Some((metadata_text, body)) = parse_block_comment_metadata(raw_source)
        && let Some(mapping) = metadata_mapping(source_path, metadata_text)?
    {
        return finalize_metadata(source_path, mapping, body);
    }
    if let Some((metadata_text, body)) = parse_comment_prefix_metadata(raw_source)
        && let Some(mapping) = metadata_mapping(source_path, &metadata_text)?
    {
        return finalize_metadata(source_path, mapping, body);
    }
    Ok((BTreeMap::new(), None, raw_source.to_owned()))
}

fn metadata_mapping(
    source_path: &Path,
    text: &str,
) -> Result<Option<serde_json::Map<String, Value>>, crate::ReportsError> {
    use sc_composer::YamlMappingError as E;
    let invalid = invalid_metadata(source_path);
    match sc_composer::parse_yaml_mapping(text) {
        Ok(mapping) => Ok(Some(mapping)),
        Err(E::Malformed) => Ok(None),
        Err(E::NonStringKey) => Err(invalid("metadata keys must be strings")),
        Err(E::UnserializableKey) => Err(invalid("key must be a string")),
    }
}

fn parse_block_comment_metadata(raw_source: &str) -> Option<(&str, String)> {
    let trimmed = raw_source.trim_start_matches(['\n', '\r', ' ', '\t']);
    let block = trimmed.strip_prefix("/*")?;
    let end = block.find("*/")?;
    let metadata_text = &block[..end];
    let body = block[end + 2..].trim_start_matches(['\n', '\r']).to_owned();
    Some((metadata_text, body))
}

fn parse_comment_prefix_metadata(raw_source: &str) -> Option<(String, String)> {
    let mut metadata_lines = Vec::new();
    let mut body_lines = Vec::new();
    let mut in_metadata = true;

    for line in raw_source.lines() {
        if in_metadata {
            if let Some(stripped) = strip_comment_prefix(line) {
                metadata_lines.push(stripped.to_owned());
                continue;
            }
            in_metadata = false;
        }
        body_lines.push(line.to_owned());
    }

    if metadata_lines.is_empty() {
        None
    } else {
        Some((metadata_lines.join("\n"), body_lines.join("\n")))
    }
}

fn strip_comment_prefix(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    for prefix in ["#", "//", "--", ";"] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return Some(rest.strip_prefix(' ').unwrap_or(rest));
        }
    }
    None
}

fn finalize_metadata(
    source_path: &Path,
    mapping: serde_json::Map<String, Value>,
    body: String,
) -> Result<ParsedMetadata, crate::ReportsError> {
    let mut metadata = BTreeMap::new();
    let mut sets = None;
    for (key, value) in mapping {
        if key == "sets" {
            let Value::Array(sequence) = value else {
                return Err(invalid_metadata(source_path)(
                    "metadata field 'sets' must be a YAML sequence of strings",
                ));
            };
            let parsed_sets = sequence
                .into_iter()
                .map(|item| {
                    item.as_str().map(str::to_owned).ok_or_else(|| {
                        invalid_metadata(source_path)(
                            "metadata field 'sets' must contain only strings",
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            sets = Some(parsed_sets);
            continue;
        }

        metadata.insert(key, value);
    }

    Ok((metadata, sets, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_metadata_preserves_the_report_spec_error_and_parser_cause() {
        use std::error::Error;
        let error = parse_metadata(Path::new("broken.toml"), "[spec").unwrap_err();
        assert_eq!(error.code(), sc_composer::codes::ERR_CONFIG_PARSE);
        assert_eq!(error.to_string(), "invalid metadata in broken.toml");
        let source = error.source().unwrap();
        assert!(source.is::<sc_error::Error>());
        assert!(source.source().unwrap().is::<toml::de::Error>());
    }

    #[test]
    fn metadata_mapping_keeps_sets_and_body_while_non_mappings_stay_raw() {
        let valid = "/*\ntitle: Example\nsets: [publish, review]\n*/\nSELECT 1;\n";
        let (metadata, sets, body) = parse_metadata(Path::new("query.sql"), valid).unwrap();
        assert_eq!(metadata["title"], serde_json::json!("Example"));
        assert_eq!(sets, Some(vec!["publish".to_owned(), "review".to_owned()]));
        assert_eq!(body, "SELECT 1;\n");
        for raw in ["/* plain text */\nbody", "/* broken: [ */\nbody"] {
            let (metadata, sets, body) = parse_metadata(Path::new("query.sql"), raw).unwrap();
            assert!(metadata.is_empty());
            assert!(sets.is_none());
            assert_eq!(body, raw);
        }
        let error = parse_metadata(Path::new("query.sql"), "/* {1: value} */\nbody").unwrap_err();
        assert_eq!(error.to_string(), "invalid metadata in query.sql");
        assert!(
            std::error::Error::source(&error)
                .unwrap()
                .to_string()
                .contains("metadata keys must be strings")
        );
    }

    #[test]
    fn markdown_heading_without_mapping_is_preserved_as_body() {
        let source = "# Title\nBody text\n";
        let (metadata, sets, body) = parse_metadata(Path::new("readme.md"), source).unwrap();
        assert!(metadata.is_empty());
        assert!(sets.is_none());
        assert_eq!(body, source);
    }

    #[test]
    fn metadata_bytes_match_the_retired_yaml_serde_decoder() {
        let cases = [
            (
                "title: Example\nn: 18446744073709551615\nneg: -9223372036854775808\nf: 1.50\nb: true\nz: ~\nq: '012'",
                "{\"b\":true,\"f\":1.5,\"n\":18446744073709551615,\"neg\":-9223372036854775808,\"q\":\"012\",\"title\":\"Example\",\"z\":null}",
            ),
            ("t: !foo 1", "{\"t\":{\"!foo\":1}}"),
            ("m: {<<: {a: 1}}", "{\"m\":{\"<<\":{\"a\":1}}}"),
            ("a: &x [1]\nb: *x", "{\"a\":[1],\"b\":[1]}"),
            ("f: .inf", "{\"f\":null}"),
            ("f: .nan", "{\"f\":null}"),
            ("a: {1: x, true: y}", "{\"a\":{\"1\":\"x\",\"true\":\"y\"}}"),
            ("a: {1.5: x}", "{\"a\":{\"1.5\":\"x\"}}"),
        ];

        for (yaml, expected_json) in cases {
            let raw = format!("/*\n{yaml}\n*/\nbody\n");
            let (metadata, sets, body) = parse_metadata(Path::new("query.sql"), &raw).unwrap();
            assert_eq!(
                serde_json::to_string(&metadata).unwrap(),
                expected_json,
                "{yaml}"
            );
            assert!(sets.is_none(), "{yaml}");
            assert_eq!(body, "body\n", "{yaml}");
        }

        let raw = "/*\nsets: [a, b]\n*/\nbody\n";
        let (metadata, sets, body) = parse_metadata(Path::new("query.sql"), raw).unwrap();
        assert!(metadata.is_empty());
        assert_eq!(sets, Some(vec!["a".to_owned(), "b".to_owned()]));
        assert_eq!(body, "body\n");

        for yaml in ["n: 18446744073709551616", "1: v\nbroken: ["] {
            let raw = format!("/*\n{yaml}\n*/\nbody\n");
            let (metadata, sets, body) = parse_metadata(Path::new("query.sql"), &raw).unwrap();
            assert!(metadata.is_empty(), "{yaml}");
            assert!(sets.is_none(), "{yaml}");
            assert_eq!(body, raw, "{yaml}");
        }

        for (yaml, expected_source) in [
            ("a: {~: x}", "key must be a string"),
            ("a: {~: x}\n1: v", "key must be a string"),
            ("1: v", "metadata keys must be strings"),
        ] {
            let raw = format!("/*\n{yaml}\n*/\nbody\n");
            let error = parse_metadata(Path::new("query.sql"), &raw).unwrap_err();
            assert_eq!(error.to_string(), "invalid metadata in query.sql", "{yaml}");
            assert_eq!(
                std::error::Error::source(&error).unwrap().to_string(),
                expected_source,
                "{yaml}"
            );
        }
    }
}
