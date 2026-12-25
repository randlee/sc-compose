use std::path::PathBuf;

use sc_sha_go::{
    CanonicalSource, ResolvedIncludeEdge, ResolvedTemplateManifest, ResolvedTemplateNode,
    ScShaError, add_to_set_total, calculate_composition_hash, calculate_hash, calculate_item_hash,
    calculate_set_hash, empty_set_total, remove_from_set_total,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Vectors {
    hash_cases: Vec<HashCase>,
    composition_cases: Vec<CompositionCase>,
    item_cases: Vec<ItemCase>,
    total_cases: Vec<TotalCase>,
    #[serde(rename = "set_cases")]
    sets: Vec<SetCase>,
}

#[derive(Deserialize)]
struct ItemCase {
    name: String,
    fields_hex: Vec<String>,
    sha256: String,
}

#[derive(Deserialize)]
struct TotalCase {
    name: String,
    start_hex: String,
    steps: Vec<TotalStep>,
    total_hex: Option<String>,
    error_code: Option<String>,
}

#[derive(Deserialize)]
struct TotalStep {
    op: String,
    item_sha256: String,
}

#[derive(Deserialize)]
struct SetCase {
    name: String,
    header_hex: Vec<String>,
    total_hex: String,
    sha256: Option<String>,
    error_code: Option<String>,
}

#[derive(Deserialize)]
struct HashCase {
    name: String,
    utf8_file_bytes_hex: String,
    sha256: Option<String>,
    error_code: Option<String>,
}

#[derive(Deserialize)]
struct CompositionCase {
    name: String,
    manifest: ManifestCase,
    sha256: Option<String>,
    error_code: Option<String>,
}

#[derive(Deserialize)]
struct ManifestCase {
    schema: String,
    nodes: Vec<NodeCase>,
    edges: Vec<EdgeCase>,
}

#[derive(Deserialize)]
struct NodeCase {
    source: SourceCase,
    sha256: String,
}

#[derive(Deserialize)]
struct EdgeCase {
    parent: SourceCase,
    child: SourceCase,
    occurrence: u32,
}

#[derive(Deserialize)]
struct SourceCase {
    kind: String,
    value: String,
}

fn vectors() -> Vectors {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/conformance-v1.json");
    let text = std::fs::read_to_string(path).expect("read shared conformance vectors");
    serde_json::from_str(&text).expect("parse shared conformance vectors")
}

fn decode_hex(value: &str) -> Vec<u8> {
    assert_eq!(value.len() % 2, 0, "hex has an even length");
    value
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).expect("hex is ASCII"), 16)
                .expect("valid hex byte")
        })
        .collect()
}

fn source(source: SourceCase) -> CanonicalSource {
    match source.kind.as_str() {
        "local_path" => CanonicalSource::LocalPath {
            value: source.value,
        },
        "url" => CanonicalSource::Url {
            value: source.value,
        },
        other => panic!("unexpected test source kind: {other}"),
    }
}

fn manifest(manifest: ManifestCase) -> ResolvedTemplateManifest {
    ResolvedTemplateManifest {
        schema: manifest.schema,
        nodes: manifest
            .nodes
            .into_iter()
            .map(|node| ResolvedTemplateNode {
                source: source(node.source),
                sha256: node.sha256,
            })
            .collect(),
        edges: manifest
            .edges
            .into_iter()
            .map(|edge| ResolvedIncludeEdge {
                parent: source(edge.parent),
                child: source(edge.child),
                occurrence: edge.occurrence,
            })
            .collect(),
    }
}

fn error_code(error: &ScShaError) -> &str {
    match error {
        ScShaError::InvalidUtf8 { code, .. }
        | ScShaError::InvalidDigest { code, .. }
        | ScShaError::InvalidCanonicalSource { code, .. }
        | ScShaError::InvalidManifest { code, .. }
        | ScShaError::UnsupportedManifestSchema { code, .. }
        | ScShaError::DuplicateSource { code, .. }
        | ScShaError::UnknownEdgeEndpoint { code, .. } => code,
    }
}

#[test]
fn adapter_matches_shared_hash_vectors() {
    for case in vectors().hash_cases {
        match (case.sha256, case.error_code) {
            (Some(expected), None) => assert_eq!(
                calculate_hash(decode_hex(&case.utf8_file_bytes_hex))
                    .expect("valid vector")
                    .sha256,
                expected,
                "{}",
                case.name
            ),
            (None, Some(expected)) => assert_eq!(
                error_code(
                    &calculate_hash(decode_hex(&case.utf8_file_bytes_hex))
                        .expect_err("invalid vector")
                ),
                expected,
                "{}",
                case.name
            ),
            _ => panic!("{} must define exactly one expected result", case.name),
        }
    }
}

#[test]
fn adapter_matches_shared_composition_vectors() {
    for case in vectors().composition_cases {
        match (case.sha256, case.error_code) {
            (Some(expected), None) => assert_eq!(
                calculate_composition_hash(manifest(case.manifest))
                    .expect("valid vector")
                    .sha256,
                expected,
                "{}",
                case.name
            ),
            (None, Some(expected)) => assert_eq!(
                error_code(
                    &calculate_composition_hash(manifest(case.manifest))
                        .expect_err("invalid vector")
                ),
                expected,
                "{}",
                case.name
            ),
            _ => panic!("{} must define exactly one expected result", case.name),
        }
    }
}

#[test]
fn adapter_matches_shared_item_vectors() {
    for case in vectors().item_cases {
        let fields = case
            .fields_hex
            .iter()
            .map(|field| decode_hex(field))
            .collect();
        assert_eq!(
            calculate_item_hash(fields).sha256,
            case.sha256,
            "{}",
            case.name
        );
    }
}

#[test]
fn adapter_matches_shared_total_vectors() {
    assert_eq!(empty_set_total(), vec![0; 32]);
    for case in vectors().total_cases {
        let mut result = Ok(decode_hex(&case.start_hex));
        for step in case.steps {
            result = result.and_then(|total| match step.op.as_str() {
                "add" => add_to_set_total(total, step.item_sha256),
                "remove" => remove_from_set_total(total, step.item_sha256),
                other => panic!("unknown vector operation {other}"),
            });
        }
        match (result, case.total_hex, case.error_code) {
            (Ok(actual), Some(expected), None) => {
                assert_eq!(actual, decode_hex(&expected), "{}", case.name);
            }
            (Err(error), None, Some(expected)) => {
                assert_eq!(error_code(&error), expected, "{}", case.name);
            }
            _ => panic!("{} has an unexpected result", case.name),
        }
    }
}

#[test]
fn adapter_matches_shared_set_vectors() {
    for case in vectors().sets {
        let header = case
            .header_hex
            .iter()
            .map(|field| decode_hex(field))
            .collect();
        let result = calculate_set_hash(header, decode_hex(&case.total_hex));
        match (result, case.sha256, case.error_code) {
            (Ok(actual), Some(expected), None) => {
                assert_eq!(actual.sha256, expected, "{}", case.name);
            }
            (Err(error), None, Some(expected)) => {
                assert_eq!(error_code(&error), expected, "{}", case.name);
            }
            _ => panic!("{} has an unexpected result", case.name),
        }
    }
}
