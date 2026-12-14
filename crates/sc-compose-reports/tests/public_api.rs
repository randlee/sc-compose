use sc_compose_reports::{
    ReportsIndexOptions, ReportsInitOptions, ReportsVerifyOptions, report_catalog, reports_index,
    reports_init, reports_verify,
};
use sc_composer::DiagnosticCode;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("sc-reports-api-{}-{n}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("create scratch directory: {error}"),
            }
        }
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove scratch directory");
    }
}

#[test]
fn scaffold_catalog_and_missing_evidence_are_available_from_library() {
    let root = Scratch::new();
    let init = reports_init(&root.0, ReportsInitOptions).expect("initialize reports");
    assert!(!init.created_paths.is_empty());
    let catalog = report_catalog(&root.0).expect("read generated catalog");
    assert_eq!(catalog.reports.len(), 1);
    assert_eq!(catalog.reports[0].id, "smoke");
    let catalog_json = serde_json::to_value(&catalog).expect("serialize catalog");
    assert_eq!(catalog_json["report_count"], 1);
    assert_eq!(catalog_json["reports"][0]["id"], "smoke");
    let index = reports_index(&root.0, ReportsIndexOptions).expect("build index");
    let index_json = serde_json::to_value(index).expect("serialize index");
    assert_eq!(index_json["report_count"], 1);
    assert_eq!(index_json["entries"][0]["report_id"], "smoke");
    let error =
        reports_verify(&root.0, ReportsVerifyOptions).expect_err("smoke evidence is absent");
    assert_eq!(error.code(), Some(DiagnosticCode::ErrConfigParse));
}

#[test]
fn missing_template_is_rejected_before_creating_output() {
    use sc_compose_reports::{ReportRenderManyOptions, SourceSetDefinition, report_render_many};
    let root = Scratch::new();
    let options = ReportRenderManyOptions {
        source_set: SourceSetDefinition {
            id: "sample".into(),
            glob: "input/*.txt".into(),
            template: None,
            output_dir: "out".into(),
        },
    };
    let error = report_render_many(&root.0, options).expect_err("missing template must fail");
    assert_eq!(error.code(), Some(DiagnosticCode::ErrConfigParse));
    assert!(!root.0.join("out").exists());
}
