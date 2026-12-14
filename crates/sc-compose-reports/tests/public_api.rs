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

#[test]
fn finalize_refuses_traversal_and_absolute_report_ids_before_writing() {
    use sc_compose_reports::{ReportsFinalizeOptions, reports_finalize};
    let root = Scratch::new();
    for (id, entrypoint) in [
        (
            "demo".to_owned(),
            PathBuf::from("reports/latest/demo/../../outside"),
        ),
        (
            "../escape".to_owned(),
            PathBuf::from("reports/latest/../escape/index.html"),
        ),
        (
            root.0.join("absolute").display().to_string(),
            root.0.join("absolute/index.html"),
        ),
    ] {
        let error = reports_finalize(
            &root.0,
            ReportsFinalizeOptions {
                report_id: id,
                kind: "custom".into(),
                status: "pass".into(),
                entrypoint,
                artifacts: Vec::new(),
                archive: false,
            },
        )
        .expect_err("unsafe output must be rejected");
        assert_eq!(error.code(), Some(DiagnosticCode::ErrConfigParse));
        assert!(!root.0.join("reports/latest/demo/report.json").exists());
    }
}

#[test]
fn finalize_rejects_escaping_artifacts_even_without_archive() {
    use sc_compose_reports::{ReportsFinalizeOptions, reports_finalize};
    let root = Scratch::new();
    let options = ReportsFinalizeOptions {
        report_id: "demo".into(),
        kind: "custom".into(),
        status: "pass".into(),
        entrypoint: "reports/latest/demo/index.html".into(),
        artifacts: vec!["reports/latest/demo/../../escape.txt".into()],
        archive: false,
    };
    reports_finalize(&root.0, options).expect_err("unsafe artifact must fail");
    assert!(!root.0.join("reports/latest/demo/report.json").exists());
}

#[test]
fn duplicate_render_outputs_are_rejected_before_creating_output() {
    use sc_compose_reports::{
        ReportRenderManyOptions, SourceSetDefinition, TemplateChoice, report_render_many,
    };
    let root = Scratch::new();
    fs::create_dir(root.0.join("docs")).unwrap();
    fs::write(root.0.join("docs/a.md"), "first").unwrap();
    fs::write(root.0.join("docs/a.txt"), "second").unwrap();
    fs::write(root.0.join("panel.html.j2"), "{{ body }}").unwrap();
    let options = ReportRenderManyOptions {
        source_set: SourceSetDefinition {
            id: "test".into(),
            glob: "docs/*".into(),
            template: Some(TemplateChoice::Selector("panel.html.j2".into())),
            output_dir: "out".into(),
        },
    };
    let error = report_render_many(&root.0, options).expect_err("duplicate output must fail");
    assert_eq!(error.code(), Some(DiagnosticCode::ErrConfigParse));
    assert!(!root.0.join("out").exists());
}

#[test]
fn glob_treats_metacharacters_in_workspace_as_literal() {
    use sc_compose_reports::{
        ReportRenderManyOptions, SourceSetDefinition, TemplateChoice, report_render_many,
    };
    let scratch = Scratch::new();
    let root = scratch.0.join("repo[1]");
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("docs/a.txt"), "hello").unwrap();
    fs::write(root.join("panel.html.j2"), "{{ body }}").unwrap();
    let options = ReportRenderManyOptions {
        source_set: SourceSetDefinition {
            id: "test".into(),
            glob: "docs/*.txt".into(),
            template: Some(TemplateChoice::Selector("panel.html.j2".into())),
            output_dir: "out".into(),
        },
    };
    let result = report_render_many(&root, options).unwrap();
    assert_eq!(result.entries.len(), 1);
    assert_eq!(
        fs::read_to_string(root.join("out/docs/a.html")).unwrap(),
        "hello"
    );
}

#[test]
fn render_many_rejects_escaping_output_directory() {
    use sc_compose_reports::{
        ReportRenderManyOptions, SourceSetDefinition, TemplateChoice, report_render_many,
    };
    let root = Scratch::new();
    fs::write(root.0.join("panel.html.j2"), "{{ body }}").unwrap();
    for output_dir in [PathBuf::from("nested/../escape"), root.0.join("absolute")] {
        let options = ReportRenderManyOptions {
            source_set: SourceSetDefinition {
                id: "test".into(),
                glob: "*.txt".into(),
                template: Some(TemplateChoice::Selector("panel.html.j2".into())),
                output_dir,
            },
        };
        report_render_many(&root.0, options).expect_err("unsafe output directory must fail");
    }
}

#[test]
fn render_spec_rejects_traversal_before_writing() {
    use sc_compose_reports::{ReportsRenderSpecOptions, reports_render_spec};
    let root = Scratch::new();
    fs::write(root.0.join("spec.toml"), "[spec]\nkind = 'state_machine'\nid = '../outside'\ntitle = 'Test'\n[[states]]\nid = 'open'\n").unwrap();
    let error = reports_render_spec(
        &root.0,
        ReportsRenderSpecOptions {
            spec_path: "spec.toml".into(),
            archive: false,
        },
    )
    .expect_err("unsafe report ID");
    assert_eq!(error.code(), Some(DiagnosticCode::ErrConfigParse));
    assert!(!root.0.join("reports/outside/index.mmd").exists());
}
