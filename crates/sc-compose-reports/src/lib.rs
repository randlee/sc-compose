//! Report discovery, rendering and publication.

mod error;
mod path_utils;
mod reporting;
pub use error::{ErrorDetail, ReportsError};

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
use reporting::{
    output::OutputError, publish_manifest::PublishManifestError, render_many::RenderManyError,
};
use sc_composer::{CompositionObserver, ConfiningRoot};
use std::path::{Path, PathBuf};

/// Options for report scaffold initialization.
#[derive(Debug, Default)]
pub struct ReportsInitOptions;
/// Options for report index generation.
#[derive(Debug, Default)]
pub struct ReportsIndexOptions;
/// Options for required evidence verification.
#[derive(Debug, Default)]
pub struct ReportsVerifyOptions;
/// Options for publishing the manifest.
#[derive(Debug, Default)]
pub struct ReportsPublishManifestOptions;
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
/// Options for rendering a source set.
#[derive(Debug, Clone)]
pub struct ReportRenderManyOptions {
    pub source_set: SourceSetDefinition,
}

/// Initialize the report scaffold.
/// # Errors
/// Returns an error when the root or scaffold cannot be created.
pub fn reports_init(root: &Path, _: ReportsInitOptions) -> Result<ReportsInitResult, ReportsError> {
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
    reporting::catalog::load_report_catalog(root).map_err(config_error)
}
/// Build the report index.
/// # Errors
/// Returns an error if the index cannot be built.
pub fn reports_index(root: &Path, _: ReportsIndexOptions) -> Result<ReportIndex, ReportsError> {
    reporting::index::build_report_index(root).map_err(config_error)
}
/// Verify required report evidence.
/// # Errors
/// Returns an error if verification fails.
pub fn reports_verify(
    root: &Path,
    _: ReportsVerifyOptions,
) -> Result<ReportVerifyResult, ReportsError> {
    reporting::index::verify_required_reports(root).map_err(config_error)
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
    reporting::output::finalize_report_outputs(root, &options)
        .map_err(|error| classify(error, OutputError::is_write, None))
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
    options: ReportRenderManyOptions,
) -> Result<RenderManyResult, ReportsError> {
    reporting::render_many::render_many(&reporting::render_many::RenderManyRequest {
        root: root.to_owned(),
        source_set: options.source_set,
    })
    .map_err(|error| classify(error, RenderManyError::is_write, None))
}
/// Publish a report manifest.
/// # Errors
/// Returns an error when the manifest cannot be built or written.
pub fn reports_publish_manifest(
    root: &Path,
    _: ReportsPublishManifestOptions,
) -> Result<PublishManifestResult, ReportsError> {
    reporting::publish_manifest::write_publish_manifest(root)
        .map_err(|error| classify(error, PublishManifestError::is_write, None))
}

pub(crate) fn classify<E: std::error::Error + Send + Sync + 'static>(
    error: E,
    is_write: fn(&E) -> bool,
    context: Option<&str>,
) -> ReportsError {
    let write = is_write(&error);
    let mut detail = ErrorDetail::new(error);
    if let Some(context) = context {
        detail = detail.context(context);
    }
    if write {
        ReportsError::render_write(detail)
    } else {
        ReportsError::config(detail)
    }
}

fn config_error(error: impl std::error::Error + Send + Sync + 'static) -> ReportsError {
    ReportsError::config(ErrorDetail::new(error))
}
