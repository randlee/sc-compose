use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::FormatItem;
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;

use crate::path_utils::{to_forward_slash, to_forward_slash_all};

use super::FinalizeReportRequest;
use crate::messages::REPORT_TIME_FORMAT;

const ARCHIVE_TIMESTAMP_FORMAT: &[FormatItem<'static>] =
    format_description!("[year]-[month]-[day]T[hour]-[minute]-[second]Z");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportMetadata {
    pub report_id: String,
    pub kind: String,
    pub produced_at: String,
    pub status: String,
    pub entrypoint: String,
    pub artifacts: Vec<String>,
}

pub(super) fn timestamp_pair() -> Result<(String, String), crate::ReportsError> {
    let now = OffsetDateTime::now_utc();
    let produced_at = now
        .format(&Rfc3339)
        .map_err(|source| sc_error::Error::internal(REPORT_TIME_FORMAT).with_source(source))?;
    let archive_label = now
        .format(ARCHIVE_TIMESTAMP_FORMAT)
        .map_err(|source| sc_error::Error::internal(REPORT_TIME_FORMAT).with_source(source))?;
    Ok((produced_at, archive_label))
}

pub(super) fn build(
    request: &FinalizeReportRequest,
    produced_at: String,
    artifacts: &[std::path::PathBuf],
) -> ReportMetadata {
    ReportMetadata {
        report_id: request.report_id.clone(),
        kind: request.kind.clone(),
        produced_at,
        status: request.status.clone(),
        entrypoint: to_forward_slash(&request.entrypoint),
        artifacts: to_forward_slash_all(artifacts),
    }
}
