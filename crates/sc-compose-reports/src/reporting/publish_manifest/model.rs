use std::path::PathBuf;

use serde::Serialize;

pub const PUBLISH_MANIFEST_RELATIVE_PATH: &str = "reports/latest/publish-manifest.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublishManifestFile {
    pub role: String,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub path: PathBuf,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub publish_to: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublishManifestReport {
    pub report_id: String,
    pub kind: String,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub entrypoint: PathBuf,
    #[serde(serialize_with = "crate::path_utils::serialize_opt_path")]
    pub archive_root: Option<PathBuf>,
    pub files: Vec<PublishManifestFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublishManifest {
    pub generated_at: String,
    pub reports: Vec<PublishManifestReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublishManifestResult {
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub manifest_path: PathBuf,
    pub report_count: usize,
    pub manifest: PublishManifest,
}
