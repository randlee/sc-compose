use std::path::{Path, PathBuf};

use crate::ReportsError;
use crate::messages::REPORT_SERIALIZE_METADATA;
use serde::Serialize;

mod layout;
mod materialization;
mod metadata;

pub use layout::{ARCHIVE_ROOT_RELATIVE_PATH, LATEST_ROOT_RELATIVE_PATH};
pub(super) use layout::{latest_report_root, validate_artifact, validate_report_id};
pub use metadata::ReportMetadata;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MaterializedReport {
    pub report_id: String,
    pub kind: String,
    pub produced_at: String,
    pub status: String,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub entrypoint: PathBuf,
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub metadata: PathBuf,
    #[serde(rename = "artifacts")]
    #[serde(serialize_with = "crate::path_utils::serialize_paths")]
    pub latest_artifacts: Vec<PathBuf>,
    #[serde(serialize_with = "crate::path_utils::serialize_paths")]
    pub archived_artifacts: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinalizeReportRequest {
    pub report_id: String,
    pub kind: String,
    pub status: String,
    pub entrypoint: PathBuf,
    pub artifacts: Vec<PathBuf>,
    pub archive: bool,
}

pub fn finalize_report_outputs(
    root: &Path,
    request: &FinalizeReportRequest,
) -> Result<MaterializedReport, ReportsError> {
    let latest_report_root =
        layout::validated_report_root(&request.entrypoint, &request.report_id)?;
    let metadata_path = latest_report_root.join("report.json");
    let latest_artifacts: Vec<_> = std::iter::once(request.entrypoint.clone())
        .chain(
            request
                .artifacts
                .iter()
                .filter(|artifact| *artifact != &request.entrypoint)
                .cloned(),
        )
        .chain(std::iter::once(metadata_path.clone()))
        .collect();
    let relative_artifacts = latest_artifacts
        .iter()
        .map(|artifact| {
            layout::validate_artifact(artifact, &latest_report_root)
                .map(|relative| (artifact.clone(), relative))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (produced_at, archive_label) = metadata::timestamp_pair()?;
    let metadata = metadata::build(request, produced_at.clone(), &latest_artifacts);
    crate::path_utils::write_creating_parent(
        &root.join(&metadata_path),
        &serde_json::to_vec_pretty(&metadata)
            .map_err(|source| crate::error::config(REPORT_SERIALIZE_METADATA.to_owned(), source))?,
    )?;
    let archived_artifacts = if request.archive {
        materialization::archive_artifacts(
            root,
            &layout::archive_root(&archive_label, &request.report_id),
            &relative_artifacts,
        )?
    } else {
        Vec::new()
    };
    Ok(MaterializedReport {
        report_id: request.report_id.clone(),
        kind: request.kind.clone(),
        produced_at,
        status: request.status.clone(),
        entrypoint: request.entrypoint.clone(),
        metadata: metadata_path,
        latest_artifacts,
        archived_artifacts,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{FinalizeReportRequest, finalize_report_outputs};
    use crate::fs_fixture::{temp_root, write_file as fixture_write_file};

    fn latest_request(archive: bool) -> FinalizeReportRequest {
        FinalizeReportRequest {
            report_id: "demo".to_owned(),
            kind: "smoke".to_owned(),
            status: "complete".to_owned(),
            entrypoint: PathBuf::from("reports/latest/demo/index.html"),
            artifacts: vec![
                PathBuf::from("reports/latest/demo/index.html"),
                PathBuf::from("reports/latest/demo/assets/style.css"),
            ],
            archive,
        }
    }

    #[test]
    fn report_error_chain_contains_io_cause_once() {
        use std::error::Error;
        let error = crate::error::write(
            Path::new("reports"),
            std::io::Error::other("controlled io failure"),
        );
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_RENDER_WRITE));
        assert_eq!(error.class(), sc_composer::codes::RENDER);
        assert_eq!(error.to_string(), "failed to write reports");
        let mut messages = vec![error.to_string()];
        let mut cause = error.source();
        assert!(cause.is_some_and(|source| source.downcast_ref::<std::io::Error>().is_some()));
        while let Some(current) = cause {
            messages.push(current.to_string());
            cause = current.source();
        }
        assert_eq!(
            messages.join(": ").matches("controlled io failure").count(),
            1
        );
    }

    fn write_file(root: &Path, relative: &Path, contents: &str) {
        fixture_write_file(&root.join(relative), contents);
    }

    #[test]
    fn latest_and_archive_materialization_preserves_layout_and_order() {
        let root = temp_root("layout");
        let request = latest_request(true);
        write_file(&root, &request.artifacts[0], "<html>report</html>");
        write_file(&root, &request.artifacts[1], "body{}");

        let materialized = finalize_report_outputs(&root, &request).unwrap();

        assert_eq!(
            materialized.latest_artifacts,
            vec![
                PathBuf::from("reports/latest/demo/index.html"),
                PathBuf::from("reports/latest/demo/assets/style.css"),
                PathBuf::from("reports/latest/demo/report.json"),
            ]
        );
        assert_eq!(materialized.archived_artifacts.len(), 3);
        assert!(
            materialized
                .archived_artifacts
                .iter()
                .all(|path| path.starts_with("reports/archive/"))
        );
        assert_eq!(
            fs::read_to_string(root.join(&materialized.archived_artifacts[0])).unwrap(),
            "<html>report</html>"
        );
        assert_eq!(
            fs::read_to_string(root.join(&materialized.archived_artifacts[1])).unwrap(),
            "body{}"
        );

        let metadata: serde_json::Value = serde_json::from_slice(
            &fs::read(root.join("reports/latest/demo/report.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(metadata["report_id"], "demo");
        assert_eq!(metadata["kind"], "smoke");
        assert_eq!(metadata["status"], "complete");
        assert_eq!(metadata["entrypoint"], "reports/latest/demo/index.html");
        assert_eq!(
            metadata["artifacts"],
            serde_json::json!([
                "reports/latest/demo/index.html",
                "reports/latest/demo/assets/style.css",
                "reports/latest/demo/report.json"
            ])
        );
        assert!(metadata["produced_at"].as_str().unwrap().contains('T'));
    }

    #[test]
    fn finalize_rejects_outside_artifacts_and_keeps_entrypoint_first() {
        let root = temp_root("containment");
        let request = FinalizeReportRequest {
            report_id: "demo".to_owned(),
            kind: "smoke".to_owned(),
            status: "complete".to_owned(),
            entrypoint: PathBuf::from("reports/latest/demo/index.html"),
            artifacts: vec![PathBuf::from("outside.txt")],
            archive: false,
        };
        let error = super::finalize_report_outputs(&root, &request).unwrap_err();
        assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_PARSE));
        assert_eq!(error.class(), sc_composer::codes::CONFIG);
        let latest_report_root = super::layout::latest_report_root("demo");
        assert_eq!(
            error.to_string(),
            format!(
                "invalid report output path outside.txt: artifact must remain under {}",
                latest_report_root.display()
            )
        );

        let valid = FinalizeReportRequest {
            artifacts: vec![
                request.entrypoint.clone(),
                PathBuf::from("reports/latest/demo/second.html"),
            ],
            ..request
        };
        write_file(&root, &valid.entrypoint, "entrypoint");
        write_file(&root, &valid.artifacts[1], "second");
        let materialized = super::finalize_report_outputs(&root, &valid).unwrap();
        assert_eq!(
            materialized.latest_artifacts,
            vec![
                PathBuf::from("reports/latest/demo/index.html"),
                PathBuf::from("reports/latest/demo/second.html"),
                PathBuf::from("reports/latest/demo/report.json"),
            ]
        );
    }

    #[test]
    fn metadata_write_overwrites_previous_status_and_content() {
        let root = temp_root("overwrite");
        let mut request = latest_request(false);
        write_file(&root, &request.artifacts[0], "v1");
        write_file(&root, &request.artifacts[1], "style-v1");
        finalize_report_outputs(&root, &request).unwrap();

        request.status = "replaced".to_owned();
        fs::write(root.join(&request.artifacts[0]), "v2").unwrap();
        finalize_report_outputs(&root, &request).unwrap();

        let metadata: serde_json::Value = serde_json::from_slice(
            &fs::read(root.join("reports/latest/demo/report.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(metadata["status"], "replaced");
        assert_eq!(metadata["artifacts"][0], "reports/latest/demo/index.html");
    }

    #[test]
    fn filesystem_failures_preserve_output_error_categories() {
        let missing_root = temp_root("copy-error");
        let mut missing = latest_request(true);
        missing.artifacts[1] = PathBuf::from("reports/latest/demo/missing.css");
        write_file(&missing_root, &missing.artifacts[0], "entrypoint");
        let copy_error = finalize_report_outputs(&missing_root, &missing).unwrap_err();
        assert_eq!(
            copy_error.code(),
            Some(sc_composer::codes::ERR_RENDER_WRITE)
        );
        assert_eq!(copy_error.class(), sc_composer::codes::RENDER);
        let archive_label = fs::read_dir(missing_root.join("reports/archive"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .file_name();
        let archive_destination = missing_root
            .join("reports/archive")
            .join(archive_label)
            .join("demo")
            .join("missing.css");
        assert_eq!(
            copy_error.to_string(),
            format!(
                "failed to copy report artifact {} to {}",
                missing_root.join(&missing.artifacts[1]).display(),
                archive_destination.display()
            )
        );
        assert!(
            std::error::Error::source(&copy_error)
                .unwrap()
                .is::<std::io::Error>()
        );

        let create_root = temp_root("create-error");
        fs::write(create_root.join("reports"), "not-a-directory").unwrap();
        let create_request = latest_request(false);
        let create_error = finalize_report_outputs(&create_root, &create_request).unwrap_err();
        assert_eq!(
            create_error.code(),
            Some(sc_composer::codes::ERR_RENDER_WRITE)
        );
        assert_eq!(create_error.class(), sc_composer::codes::RENDER);
        assert_eq!(
            create_error.to_string(),
            format!(
                "failed to write {}",
                create_root
                    .join(super::layout::latest_report_root("demo"))
                    .display()
            )
        );
        assert!(
            std::error::Error::source(&create_error)
                .unwrap()
                .is::<std::io::Error>()
        );

        let write_root = temp_root("write-error");
        let write_request = latest_request(false);
        write_file(&write_root, &write_request.artifacts[0], "entrypoint");
        write_file(&write_root, &write_request.artifacts[1], "style");
        fs::create_dir_all(write_root.join("reports/latest/demo/report.json")).unwrap();
        let write_error = finalize_report_outputs(&write_root, &write_request).unwrap_err();
        assert_eq!(
            write_error.code(),
            Some(sc_composer::codes::ERR_RENDER_WRITE)
        );
        assert_eq!(write_error.class(), sc_composer::codes::RENDER);
        assert_eq!(
            write_error.to_string(),
            format!(
                "failed to write {}",
                write_root
                    .join(super::layout::latest_report_root("demo").join("report.json"))
                    .display()
            )
        );
        assert!(
            std::error::Error::source(&write_error)
                .unwrap()
                .is::<std::io::Error>()
        );
    }

    #[test]
    fn archive_directory_failures_keep_write_code_path_and_io_source() {
        use std::error::Error;

        for blocked_parent in [false, true] {
            let root = temp_root("archive-directory-failure");
            let archive = Path::new("archive/fixed");
            let expected = if blocked_parent {
                fs::write(root.join("archive"), "not a directory").unwrap();
                root.join("archive")
            } else {
                fs::create_dir_all(root.join(archive)).unwrap();
                root.join(archive)
            };
            let error = super::materialization::archive_artifacts(&root, archive, &[]).unwrap_err();
            assert_eq!(error.code(), Some(sc_composer::codes::ERR_RENDER_WRITE));
            assert_eq!(error.class(), sc_composer::codes::RENDER);
            assert_eq!(
                error.to_string(),
                format!("failed to write {}", expected.display())
            );
            assert!(error.source().unwrap().is::<std::io::Error>());
        }
    }

    #[test]
    fn output_error_display_covers_all_error_families() {
        let serialize_error = serde_json::from_str::<serde_json::Value>("not-json").unwrap_err();
        let format_error = time::Date::MIN
            .format(&time::macros::format_description!("[hour]"))
            .unwrap_err();
        let errors = [
            crate::error::config(crate::messages::REPORT_TIME_FORMAT.to_owned(), format_error),
            super::layout::validate_report_id("bad/id").unwrap_err(),
            crate::error::write(Path::new("dir"), std::io::Error::other("create")),
            crate::error::render_write(
                sc_error::fill(crate::messages::REPORT_COPY_ARTIFACT, &[&"from", &"to"]),
                std::io::Error::other("copy cause"),
            ),
            crate::error::write(Path::new("metadata"), std::io::Error::other("write cause")),
            crate::error::config(
                crate::messages::REPORT_SERIALIZE_METADATA.to_owned(),
                serialize_error,
            ),
        ];
        let expected = [
            (
                "failed to format report timestamp",
                sc_composer::codes::ERR_CONFIG_PARSE,
            ),
            (
                "invalid report output path bad/id: report id must be one normal path component",
                sc_composer::codes::ERR_CONFIG_PARSE,
            ),
            ("failed to write dir", sc_composer::codes::ERR_RENDER_WRITE),
            (
                "failed to copy report artifact from to to",
                sc_composer::codes::ERR_RENDER_WRITE,
            ),
            (
                "failed to write metadata",
                sc_composer::codes::ERR_RENDER_WRITE,
            ),
            (
                "failed to serialize report metadata",
                sc_composer::codes::ERR_CONFIG_PARSE,
            ),
        ];
        for (error, (message, code)) in errors.into_iter().zip(expected) {
            assert_eq!(error.to_string(), message);
            assert_eq!(error.code(), Some(code));
            assert_eq!(
                error.class(),
                if code == sc_composer::codes::ERR_RENDER_WRITE {
                    sc_composer::codes::RENDER
                } else {
                    sc_composer::codes::CONFIG
                }
            );
            if code == sc_composer::codes::ERR_RENDER_WRITE
                || !message.starts_with("invalid report")
            {
                assert!(std::error::Error::source(&error).is_some());
            }
        }
    }
    #[test]
    fn archive_collision_preserves_existing_evidence() {
        let root = temp_root("archive-collision");
        let latest = Path::new("reports/latest/demo");
        let archive = Path::new("reports/archive/fixed/demo");
        fs::create_dir_all(root.join(latest)).unwrap();
        fs::write(root.join(latest).join("index.html"), "new").unwrap();
        fs::create_dir_all(root.join(archive)).unwrap();
        fs::write(root.join(archive).join("index.html"), "original").unwrap();
        let artifact = latest.join("index.html");
        let result = super::materialization::archive_artifacts(
            &root,
            archive,
            &[(artifact, PathBuf::from("index.html"))],
        );
        assert!(result.is_err(), "existing archive must not be overwritten");
        assert_eq!(
            fs::read_to_string(root.join(archive).join("index.html")).unwrap(),
            "original"
        );
    }
}
