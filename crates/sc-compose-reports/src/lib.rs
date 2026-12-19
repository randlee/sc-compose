//! Report discovery, rendering and publication.

mod messages;
mod messages_tests;

mod error;
#[cfg(test)]
#[path = "../../test-support/fs_fixture.rs"]
mod fs_fixture;
mod path_utils;
mod reporting;
pub use error::ReportsError;

pub use reporting::catalog::{ReportCatalog, ReportDefinition};
pub use reporting::index::{ReportIndex, ReportIndexEntry, ReportVerifyResult};
pub use reporting::init::{ReportsInitResult, ReportsSmokeResult};
pub use reporting::output::{FinalizeReportRequest as ReportsFinalizeOptions, MaterializedReport};
pub use reporting::publish_manifest::model::{
    PublishManifest, PublishManifestFile, PublishManifestReport, PublishManifestResult,
};
pub use reporting::render_many::{
    RenderManyManifestEntry, RenderManyResult, SourceSetDefinition, TemplateChoice,
};
use sc_composer::{CompositionObserver, ConfiningRoot};
use std::path::{Path, PathBuf};

/// Options for composing the smoke report.
#[derive(Debug, Clone)]
pub struct ReportsSmokeOptions {
    pub fixture: PathBuf,
    pub vars: PathBuf,
    pub archive: bool,
    pub allowed_roots: Vec<ConfiningRoot>,
}
/// Options for rendering a semantic report spec.
#[derive(Debug, Clone)]
pub struct ReportsRenderSpecOptions {
    pub spec_path: PathBuf,
    pub archive: bool,
}

/// Initialize the report scaffold.
/// # Errors
/// Returns an error when the root or scaffold cannot be created.
pub fn reports_init(root: &Path) -> Result<ReportsInitResult, ReportsError> {
    reporting::init::init_report_scaffold(root)
}
/// Compose and publish the smoke report.
/// # Errors
/// Returns an error when the report cannot be composed or published.
pub fn reports_smoke(
    root: &Path,
    options: ReportsSmokeOptions,
    observer: &mut dyn CompositionObserver,
) -> Result<ReportsSmokeResult, ReportsError> {
    let ReportsSmokeOptions {
        fixture,
        vars,
        archive,
        allowed_roots,
    } = options;
    reporting::init::run_smoke_report(root, &fixture, &vars, archive, observer, &allowed_roots)
}
/// Read the report catalog.
/// # Errors
/// Returns an error if the catalog cannot be read or is invalid.
pub fn report_catalog(root: &Path) -> Result<ReportCatalog, ReportsError> {
    reporting::catalog::load_report_catalog(root)
        .map_err(|source| error::config(messages::REPORT_CATALOG_FAILED.to_owned(), source))
}
/// Build the report index.
/// # Errors
/// Returns an error if the index cannot be built.
pub fn reports_index(root: &Path) -> Result<ReportIndex, ReportsError> {
    reporting::index::build_report_index(root)
        .map_err(|source| error::config(messages::REPORT_INDEX_FAILED.to_owned(), source))
}
/// Verify required report evidence.
/// # Errors
/// Returns an error if verification fails.
pub fn reports_verify(root: &Path) -> Result<ReportVerifyResult, ReportsError> {
    reporting::index::verify_required_reports(root)
        .map_err(|source| error::config(messages::REPORT_VERIFY_FAILED.to_owned(), source))
}
/// Finalize report artifacts.
/// # Errors
/// Returns an error when publication fails.
#[expect(
    clippy::needless_pass_by_value,
    reason = "Keep the public owned-options API."
)]
pub fn reports_finalize(
    root: &Path,
    options: ReportsFinalizeOptions,
) -> Result<MaterializedReport, ReportsError> {
    reporting::output::finalize_report_outputs(root, &options).map_err(|source| {
        match source.into_write() {
            Ok((text, io)) => error::render_write(text, io),
            Err(other) => error::config(messages::REPORT_FINALIZE_FAILED.to_owned(), other),
        }
    })
}
/// Render a semantic report spec.
/// # Errors
/// Returns an error if the spec cannot be rendered or written.
pub fn reports_render_spec(
    root: &Path,
    options: ReportsRenderSpecOptions,
) -> Result<ReportsSmokeResult, ReportsError> {
    let ReportsRenderSpecOptions { spec_path, archive } = options;
    reporting::spec::run_render_spec_report(root, &spec_path, archive)
}
/// Render a source set.
/// # Errors
/// Returns an error when a source or template fails.
pub fn report_render_many(
    root: &Path,
    source_set: &SourceSetDefinition,
) -> Result<RenderManyResult, ReportsError> {
    reporting::render_many::render_many(root, source_set).map_err(|source| {
        match source.into_write() {
            Ok((text, io)) => error::render_write(text, io),
            Err(other) => error::config(messages::REPORT_RENDER_MANY_FAILED.to_owned(), other),
        }
    })
}
/// Publish a report manifest.
/// # Errors
/// Returns an error when the manifest cannot be built or written.
pub fn reports_publish_manifest(root: &Path) -> Result<PublishManifestResult, ReportsError> {
    reporting::publish_manifest::write_publish_manifest(root).map_err(|source| {
        match source.into_write() {
            Ok((text, io)) => error::render_write(text, io),
            Err(other) => error::config(messages::REPORT_MANIFEST_FAILED.to_owned(), other),
        }
    })
}
