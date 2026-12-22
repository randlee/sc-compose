use sc_compose_reports::{report_catalog, reports_index, reports_init, reports_verify};
use sc_composer::codes;
use std::{
    collections::BTreeMap,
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
    let init = reports_init(&root.0).expect("initialize reports");
    assert!(!init.created_paths.is_empty());
    let catalog = report_catalog(&root.0).expect("read generated catalog");
    assert_eq!(catalog.reports.len(), 1);
    assert_eq!(catalog.reports[0].id, "smoke");
    let catalog_json = serde_json::to_value(&catalog).expect("serialize catalog");
    assert_eq!(catalog_json["report_count"], 1);
    assert_eq!(catalog_json["reports"][0]["id"], "smoke");
    let index = reports_index(&root.0).expect("build index");
    let index_json = serde_json::to_value(index).expect("serialize index");
    assert_eq!(index_json["report_count"], 1);
    assert_eq!(index_json["entries"][0]["report_id"], "smoke");
    let error = reports_verify(&root.0).expect_err("smoke evidence is absent");
    assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
}

#[test]
fn missing_template_is_rejected_before_creating_output() {
    use sc_compose_reports::{SourceSetDefinition, report_render_many};
    let root = Scratch::new();
    let options = SourceSetDefinition {
        glob: "input/*.txt".into(),
        template: None,
        output_dir: "out".into(),
    };
    let error = report_render_many(&root.0, &options).expect_err("missing template must fail");
    assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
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
        assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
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
    use sc_compose_reports::{SourceSetDefinition, TemplateChoice, report_render_many};
    let root = Scratch::new();
    fs::create_dir(root.0.join("docs")).unwrap();
    fs::write(root.0.join("docs/a.md"), "first").unwrap();
    fs::write(root.0.join("docs/a.txt"), "second").unwrap();
    fs::write(root.0.join("panel.html.j2"), "{{ body }}").unwrap();
    let options = SourceSetDefinition {
        glob: "docs/*".into(),
        template: Some(TemplateChoice::Selector("panel.html.j2".into())),
        output_dir: "out".into(),
    };
    let error = report_render_many(&root.0, &options).expect_err("duplicate output must fail");
    assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
    assert!(!root.0.join("out").exists());
}

#[test]
fn glob_treats_metacharacters_in_workspace_as_literal() {
    use sc_compose_reports::{SourceSetDefinition, TemplateChoice, report_render_many};
    let scratch = Scratch::new();
    let root = scratch.0.join("repo[1]");
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("docs/a.txt"), "hello").unwrap();
    fs::write(root.join("panel.html.j2"), "{{ body }}").unwrap();
    let options = SourceSetDefinition {
        glob: "docs/*.txt".into(),
        template: Some(TemplateChoice::Selector("panel.html.j2".into())),
        output_dir: "out".into(),
    };
    let result = report_render_many(&root, &options).unwrap();
    assert_eq!(result.entries.len(), 1);
    assert_eq!(
        fs::read_to_string(root.join("out/docs/a.html")).unwrap(),
        "hello"
    );
}

#[test]
fn render_many_rejects_escaping_output_directory() {
    use sc_compose_reports::{SourceSetDefinition, TemplateChoice, report_render_many};
    let root = Scratch::new();
    fs::write(root.0.join("panel.html.j2"), "{{ body }}").unwrap();
    for output_dir in [PathBuf::from("nested/../escape"), root.0.join("absolute")] {
        let options = SourceSetDefinition {
            glob: "*.txt".into(),
            template: Some(TemplateChoice::Selector("panel.html.j2".into())),
            output_dir,
        };
        report_render_many(&root.0, &options).expect_err("unsafe output directory must fail");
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
    assert_eq!(error.code(), codes::ERR_CONFIG_PARSE);
    assert!(!root.0.join("reports/outside/index.mmd").exists());
}

#[test]
fn repo_html_template_escapes_source_body() {
    use sc_compose_reports::{SourceSetDefinition, TemplateChoice, report_render_many};
    let root = Scratch::new();
    fs::create_dir(root.0.join("docs")).unwrap();
    fs::write(root.0.join("docs/a.txt"), "<script>alert(1)</script>").unwrap();
    fs::write(root.0.join("panel.html.j2"), "{{ body }}").unwrap();
    report_render_many(
        &root.0,
        &SourceSetDefinition {
            glob: "docs/*.txt".into(),
            template: Some(TemplateChoice::Selector("panel.html.j2".into())),
            output_dir: "out".into(),
        },
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(root.0.join("out/docs/a.html")).unwrap(),
        "&lt;script&gt;alert(1)&lt;/script&gt;"
    );
}

#[test]
fn repo_template_can_extend_builtin_with_same_relative_path() {
    use sc_compose_reports::{SourceSetDefinition, TemplateChoice, report_render_many};
    let root = Scratch::new();
    fs::create_dir(root.0.join("docs")).unwrap();
    fs::create_dir(root.0.join("base")).unwrap();
    fs::write(root.0.join("docs/a.txt"), "test").unwrap();
    fs::write(
        root.0.join("base/report.html.j2"),
        "{% extends \"base/report.html.j2\" %}{% block report_header %}custom header{% endblock %}",
    )
    .unwrap();
    report_render_many(
        &root.0,
        &SourceSetDefinition {
            glob: "docs/*.txt".into(),
            template: Some(TemplateChoice::Selector("base/report.html.j2".into())),
            output_dir: "out".into(),
        },
    )
    .unwrap();
    let rendered = fs::read_to_string(root.0.join("out/docs/a.html")).unwrap();
    assert!(rendered.contains("data-template-family=\"base\""));
    assert!(rendered.contains("custom header"));
}

#[test]
fn catalog_rejects_report_id_traversal() {
    let root = Scratch::new();
    reports_init(&root.0).unwrap();
    let path = root.0.join("reports/catalog/reports.toml");
    let text = fs::read_to_string(&path)
        .unwrap()
        .replace("id = \"smoke\"", "id = \"../..\"");
    fs::write(path, text).unwrap();
    let error = report_catalog(&root.0).expect_err("catalog ID traversal must be refused");
    assert_eq!(error.code(), codes::ERR_CONFIG_PARSE);
}

fn verify_invalid_metadata(report_id: &str, absolute: bool) {
    let root = Scratch::new();
    reports_init(&root.0).unwrap();
    let latest = root.0.join("reports/latest/smoke");
    fs::create_dir_all(&latest).unwrap();
    fs::write(latest.join("index.html"), "ok").unwrap();
    let artifact = if absolute {
        latest.join("index.html").display().to_string()
    } else {
        "reports/latest/smoke/index.html".to_owned()
    };
    let metadata = serde_json::json!({"report_id":report_id,"kind":"smoke","produced_at":"fixed","status":"pass","entrypoint":"reports/latest/smoke/index.html","artifacts":[artifact]});
    fs::write(
        latest.join("report.json"),
        serde_json::to_vec(&metadata).unwrap(),
    )
    .unwrap();
    let error = reports_verify(&root.0).expect_err("invalid metadata must be rejected");
    assert_eq!(error.code(), codes::ERR_CONFIG_PARSE);
}

#[test]
fn verify_rejects_mismatched_metadata_id() {
    verify_invalid_metadata("other", false);
}

#[test]
fn verify_rejects_absolute_artifacts() {
    verify_invalid_metadata("smoke", true);
}

#[test]
fn report_error_displays_the_underlying_cause() {
    use std::error::Error as _;
    let root = Scratch::new();
    let error = report_catalog(&root.0).expect_err("missing catalog");
    assert_eq!(error.code(), sc_error::standard::ERR_IO);
    assert_eq!(error.to_string(), "failed to load the report catalog");
    assert!(
        error
            .source()
            .expect("retained report catalog error")
            .to_string()
            .contains(&format!(
                "I/O failed: failed to access {}",
                root.0.join("reports/catalog/reports.toml").display()
            )),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
fn verify_reports_evidence_lookup_errors() {
    use std::error::Error as _;
    use std::os::unix::fs::symlink;
    let root = Scratch::new();
    reports_init(&root.0).unwrap();
    let latest = root.0.join("reports/latest/smoke");
    fs::create_dir_all(&latest).unwrap();
    symlink("index.html", latest.join("index.html")).unwrap();
    let error = reports_index(&root.0).expect_err("symlink loop must be reported as I/O error");
    assert_eq!(error.code(), sc_error::standard::ERR_IO);
    assert_eq!(error.to_string(), "failed to build the report index");
    assert!(
        error
            .source()
            .expect("retained report index error")
            .to_string()
            .contains(&format!(
                "I/O failed: failed to access {}",
                latest.join("index.html").display()
            )),
        "{error}"
    );
}

#[test]
fn report_smoke_preserves_the_composer_missing_vars_error() {
    use sc_compose_reports::{ReportsSmokeOptions, reports_smoke};
    use sc_composer::NoopObserver;

    let root = Scratch::new();
    fs::write(root.0.join("fixture.sc"), "hello\n").unwrap();
    let vars_path = root.0.join("missing.json");
    // Keep the path canonicalizable so reports_smoke reaches load_var_file;
    // no vars file exists at this path.
    fs::create_dir(&vars_path).unwrap();
    let canonical_vars_path = fs::canonicalize(&vars_path).unwrap();
    let original: sc_composer::ComposeError = sc_composer::load_var_file(&canonical_vars_path)
        .expect_err("missing vars file path is a directory");
    let error = reports_smoke(
        &root.0,
        ReportsSmokeOptions {
            fixture: "fixture.sc".into(),
            vars: "missing.json".into(),
            archive: false,
            allowed_roots: Vec::new(),
            skipped_roots: Vec::new(),
            root_labels: BTreeMap::new(),
        },
        &mut NoopObserver,
    )
    .expect_err("missing vars must pass through unchanged");
    assert_eq!(error.code(), original.code());
    assert_eq!(error.class(), original.class());
    assert_eq!(error.to_string(), original.to_string());
}

#[test]
fn smoke_write_failure_names_the_unwritable_output_path() {
    use sc_compose_reports::{ReportsSmokeOptions, reports_smoke};
    use sc_composer::NoopObserver;
    use std::error::Error as _;

    let root = Scratch::new();
    fs::write(root.0.join("fixture.sc"), "hello\n").unwrap();
    fs::write(root.0.join("vars.json"), "{}").unwrap();
    let blocked_path = root.0.join("reports/latest/smoke");
    fs::create_dir_all(blocked_path.parent().unwrap()).unwrap();
    fs::write(&blocked_path, "not a directory").unwrap();
    let blocked_path = fs::canonicalize(blocked_path).unwrap();

    let error = reports_smoke(
        &root.0,
        ReportsSmokeOptions {
            fixture: "fixture.sc".into(),
            vars: "vars.json".into(),
            archive: false,
            allowed_roots: Vec::new(),
            skipped_roots: Vec::new(),
            root_labels: BTreeMap::new(),
        },
        &mut NoopObserver,
    )
    .expect_err("blocked output parent must fail");

    assert_eq!(error.code(), codes::ERR_RENDER_WRITE);
    assert_eq!(error.class(), codes::RENDER);
    assert_eq!(
        error.to_string(),
        format!("failed to write {}", blocked_path.display())
    );
    assert!(error.source().unwrap().is::<std::io::Error>());
}

#[test]
fn scaffold_output_directory_failure_is_render_write() {
    let root = Scratch::new();
    fs::write(root.0.join("reports"), "not a directory").unwrap();
    let error = reports_init(&root.0).unwrap_err();
    assert_eq!(error.code(), codes::ERR_RENDER_WRITE);
}

#[test]
fn finalize_output_directory_failure_is_render_write() {
    use sc_compose_reports::{ReportsFinalizeOptions, reports_finalize};
    let root = Scratch::new();
    fs::write(root.0.join("reports"), "not a directory").unwrap();
    let error = reports_finalize(
        &root.0,
        ReportsFinalizeOptions {
            report_id: "demo".into(),
            kind: "custom".into(),
            status: "pass".into(),
            entrypoint: "reports/latest/demo/index.html".into(),
            artifacts: Vec::new(),
            archive: false,
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), codes::ERR_RENDER_WRITE);
}

#[test]
fn finalize_copy_failure_is_render_write() {
    use sc_compose_reports::{ReportsFinalizeOptions, reports_finalize};
    use std::error::Error as _;
    let root = Scratch::new();
    let error = reports_finalize(
        &root.0,
        ReportsFinalizeOptions {
            report_id: "demo".into(),
            kind: "custom".into(),
            status: "pass".into(),
            entrypoint: "reports/latest/demo/missing.html".into(),
            artifacts: Vec::new(),
            archive: true,
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), codes::ERR_RENDER_WRITE);
    assert_eq!(error.class(), codes::RENDER);
    let source = error.source().expect("copy failure context");
    assert!(source.is::<std::io::Error>());
}

#[test]
fn render_many_output_directory_failure_is_render_write() {
    use sc_compose_reports::{SourceSetDefinition, TemplateChoice, report_render_many};
    let root = Scratch::new();
    fs::create_dir(root.0.join("input")).unwrap();
    fs::write(root.0.join("input/a.txt"), "data").unwrap();
    fs::write(root.0.join("panel.html.j2"), "{{ body }}").unwrap();
    fs::write(root.0.join("out"), "not a directory").unwrap();
    let error = report_render_many(
        &root.0,
        &SourceSetDefinition {
            glob: "input/*.txt".into(),
            template: Some(TemplateChoice::Selector("panel.html.j2".into())),
            output_dir: "out".into(),
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), codes::ERR_RENDER_WRITE);
}

#[test]
fn publish_manifest_output_directory_failure_is_render_write() {
    use sc_compose_reports::reports_publish_manifest;
    let root = Scratch::new();
    fs::create_dir_all(root.0.join("reports/catalog")).unwrap();
    fs::write(root.0.join("reports/catalog/reports.toml"), "report = []\n").unwrap();
    fs::write(root.0.join("reports/latest"), "not a directory").unwrap();
    let error = reports_publish_manifest(&root.0).unwrap_err();
    assert_eq!(error.code(), codes::ERR_RENDER_WRITE);
}

#[test]
fn render_many_invalid_glob_is_config_error() {
    use sc_compose_reports::{SourceSetDefinition, TemplateChoice, report_render_many};
    let root = Scratch::new();
    fs::write(root.0.join("panel.html.j2"), "{{ body }}").unwrap();
    let error = report_render_many(
        &root.0,
        &SourceSetDefinition {
            glob: "[".into(),
            template: Some(TemplateChoice::Selector("panel.html.j2".into())),
            output_dir: "out".into(),
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
}

#[test]
fn reports_init_write_error_chain_names_cause_once() {
    use std::error::Error;
    let root = Scratch::new();
    fs::write(root.0.join("reports"), "not a directory").unwrap();
    let error = reports_init(&root.0).expect_err("write must fail");
    assert_eq!(error.class(), codes::RENDER);
    assert_eq!(error.code(), codes::ERR_RENDER_WRITE);
    let mut messages = vec![error.to_string()];
    let mut cause = error.source();
    let mut io_message = None;
    while let Some(current) = cause {
        messages.push(current.to_string());
        if let Some(io_error) = current.downcast_ref::<std::io::Error>() {
            io_message = Some(io_error.to_string());
        }
        cause = current.source();
    }
    let io_message = io_message.expect("source chain must contain the original I/O error");
    assert_eq!(messages.join(": ").matches(&io_message).count(), 1);
}

fn malformed_family_error(configuration: &str) -> sc_compose_reports::ReportsError {
    use sc_compose_reports::{SourceSetDefinition, TemplateChoice, report_render_many};
    let root = Scratch::new();
    fs::create_dir_all(root.0.join("reports/catalog")).unwrap();
    fs::write(root.0.join("reports/catalog/reports.toml"), configuration).unwrap();
    fs::write(root.0.join("input.txt"), "report body").unwrap();
    let error = report_render_many(
        &root.0,
        &SourceSetDefinition {
            glob: "*.txt".into(),
            template: Some(TemplateChoice::Family("lint".into())),
            output_dir: "out".into(),
        },
    )
    .unwrap_err();
    assert_eq!(error.class(), codes::CONFIG);
    assert_eq!(error.code(), codes::ERR_CONFIG_PARSE);
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(
        document["details"]["path"],
        root.0
            .join("reports/catalog/reports.toml")
            .to_string_lossy()
            .as_ref()
    );
    error
}

#[test]
fn render_many_family_override_with_wrong_shape_is_config_error() {
    for configuration in [
        "[reporting]\ntemplates = { lint = 'x' }",
        "reporting = 'wrong shape'",
    ] {
        malformed_family_error(configuration);
    }
}

#[test]
fn render_many_family_source_type_error_is_toml_parse() {
    use std::error::Error;
    let error = malformed_family_error("[reporting.templates.lint]\nsource = 5");
    let mut cause: Option<&(dyn Error + 'static)> = Some(&error);
    let mut parsed = false;
    while let Some(current) = cause {
        parsed |= current.downcast_ref::<toml::de::Error>().is_some();
        cause = current.source();
    }
    assert!(
        parsed,
        "typed catalog parse cause must be retained: {error}"
    );
}

#[test]
fn scaffold_files_equal_their_source_assets() {
    let root = Scratch::new();
    reports_init(&root.0).unwrap();
    for (relative, expected) in [
        (
            "reports/catalog/reports.toml",
            include_bytes!("../assets/scaffold/reports.toml").as_slice(),
        ),
        (
            "reports/smoke/reference-template.html.j2",
            include_bytes!("../assets/scaffold/reference-template.html.j2").as_slice(),
        ),
        (
            "reports/smoke/sample-vars.json",
            include_bytes!("../assets/scaffold/sample-vars.json").as_slice(),
        ),
    ] {
        assert_eq!(fs::read(root.0.join(relative)).unwrap(), expected);
    }
}

#[test]
fn family_lookup_rejects_malformed_report_shape() {
    for configuration in [
        "report = [{ id = 5 }]\n[reporting.templates.lint]\nsource = 'shared:lint'",
        "report = 'wrong shape'\n[reporting.templates.lint]\nsource = 'shared:lint'",
    ] {
        malformed_family_error(configuration);
        let root = Scratch::new();
        fs::create_dir_all(root.0.join("reports/catalog")).unwrap();
        fs::write(root.0.join("reports/catalog/reports.toml"), configuration).unwrap();
        assert_eq!(
            report_catalog(&root.0).unwrap_err().code(),
            codes::ERR_CONFIG_PARSE
        );
    }
}

#[test]
fn catalog_commands_ignore_unrelated_malformed_template_override() {
    let root = Scratch::new();
    reports_init(&root.0).unwrap();
    let catalog_path = root.0.join("reports/catalog/reports.toml");
    let mut catalog = fs::read_to_string(&catalog_path).unwrap();
    catalog.push_str("\n[reporting]\ntemplates = { lint = 'x' }\n");
    fs::write(catalog_path, catalog).unwrap();
    fs::write(root.0.join("reports/latest/smoke/index.html"), "smoke").unwrap();
    let metadata = serde_json::json!({
        "report_id":"smoke", "kind":"smoke", "produced_at":"fixed", "status":"pass",
        "entrypoint":"reports/latest/smoke/index.html", "artifacts":["reports/latest/smoke/index.html"],
    });
    fs::write(
        root.0.join("reports/latest/smoke/report.json"),
        metadata.to_string(),
    )
    .unwrap();
    assert_eq!(report_catalog(&root.0).unwrap().reports[0].id, "smoke");
    assert_eq!(reports_index(&root.0).unwrap().entries.len(), 1);
    let verified = reports_verify(&root.0).unwrap();
    assert_eq!(verified.required_count, 1);
    assert_eq!(verified.verified_count, 1);
}

#[test]
fn index_and_verify_reject_artifacts_in_another_report_root() {
    let root = Scratch::new();
    reports_init(&root.0).unwrap();
    fs::write(root.0.join("reports/latest/smoke/index.html"), "smoke").unwrap();
    fs::create_dir_all(root.0.join("reports/latest/other")).unwrap();
    fs::write(
        root.0.join("reports/latest/other/foreign.html"),
        "other report",
    )
    .unwrap();
    let metadata = serde_json::json!({
        "report_id":"smoke", "kind":"smoke", "produced_at":"fixed", "status":"pass",
        "entrypoint":"reports/latest/smoke/index.html", "artifacts":["reports/latest/other/foreign.html"],
    });
    fs::write(
        root.0.join("reports/latest/smoke/report.json"),
        metadata.to_string(),
    )
    .unwrap();
    for error in [
        reports_index(&root.0).unwrap_err(),
        reports_verify(&root.0).unwrap_err(),
        sc_compose_reports::reports_publish_manifest(&root.0).unwrap_err(),
    ] {
        assert_eq!(error.class(), codes::CONFIG);
        assert_eq!(error.code(), codes::ERR_CONFIG_PARSE);
    }
}

#[test]
fn catalog_accepts_template_families_and_custom_kind() {
    let root = Scratch::new();
    fs::create_dir_all(root.0.join("reports/catalog")).unwrap();
    for kind in [
        "public_api",
        "cli",
        "icd",
        "lint",
        "test",
        "smoke",
        "diagram",
        "state_machine",
        "sql_query",
        "custom",
    ] {
        fs::write(
            root.0.join("reports/catalog/reports.toml"),
            format!(
                r#"
[[report]]
id = "fixture"
kind = "{kind}"
producer = "test"
required = false
entrypoint = "reports/latest/fixture/index.html"
metadata = "reports/latest/fixture/report.json"
"#
            ),
        )
        .unwrap();
        let catalog =
            report_catalog(&root.0).unwrap_or_else(|error| panic!("kind {kind}: {error}"));
        assert_eq!(catalog.reports.len(), 1);
        assert_eq!(catalog.reports[0].kind, kind);
    }
}

#[test]
fn batch_path_normalization_preserves_order_and_empty_input() {
    assert_eq!(
        sc_composer::to_forward_slash_all(&[
            PathBuf::from(r"reports\latest\second.html"),
            PathBuf::from("reports/latest/first.html"),
            PathBuf::from(r"\\?\C:\reports\third.html"),
        ]),
        [
            "reports/latest/second.html",
            "reports/latest/first.html",
            "C:/reports/third.html"
        ]
    );
    assert!(sc_composer::to_forward_slash_all(&[]).is_empty());
}

#[test]
fn config_parse_from_a_file_carries_a_path() {
    use sc_compose_reports::{
        ReportsRenderSpecOptions, SourceSetDefinition, TemplateChoice, report_render_many,
        reports_render_spec,
    };
    use std::path::Path;

    fn assert_path(error: &sc_error::Error, expected: &Path) {
        assert_eq!(error.code(), codes::ERR_CONFIG_PARSE);
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(
            document["details"]["path"],
            expected.to_string_lossy().as_ref()
        );
    }

    let scratch = Scratch::new();
    let root = scratch.0.canonicalize().unwrap();
    reports_init(&root).unwrap();
    let catalog = root.join("reports/catalog/reports.toml");
    let valid_catalog = fs::read_to_string(&catalog).unwrap();
    fs::write(&catalog, "[report").unwrap();
    assert_path(&report_catalog(&root).unwrap_err(), &catalog);
    fs::write(&catalog, &valid_catalog).unwrap();

    let spec = root.join("invalid.toml");
    fs::write(&spec, "[spec").unwrap();
    let error = reports_render_spec(
        &root,
        ReportsRenderSpecOptions {
            spec_path: PathBuf::from("invalid.toml"),
            archive: false,
        },
    )
    .unwrap_err();
    assert_path(&error, &spec);

    let latest = root.join("reports/latest/smoke");
    fs::create_dir_all(&latest).unwrap();
    fs::write(latest.join("index.html"), "entrypoint").unwrap();
    let metadata = latest.join("report.json");
    fs::write(&metadata, "{").unwrap();
    assert_path(&reports_index(&root).unwrap_err(), &metadata);

    let source = root.join("invalid.sql");
    fs::write(&source, "-- sets: not-a-list\nSELECT 1;\n").unwrap();
    fs::write(root.join("panel.html.j2"), "{{ body }}").unwrap();
    let error = report_render_many(
        &root,
        &SourceSetDefinition {
            glob: "*.sql".into(),
            template: Some(TemplateChoice::Selector("panel.html.j2".into())),
            output_dir: "out".into(),
        },
    )
    .unwrap_err();
    assert_path(&error, &source);
}

#[test]
fn smoke_escape_keeps_skipped_root_details() {
    let root = Scratch::new();
    let outside = Scratch::new();
    let blocked = outside.0.join("blocked.j2");
    fs::write(&blocked, "secret").unwrap();
    fs::write(
        root.0.join("fixture.j2"),
        format!("@<{}>\n", blocked.display()),
    )
    .unwrap();
    fs::write(root.0.join("vars.json"), "{}").unwrap();
    let error = sc_compose_reports::reports_smoke(
        &root.0,
        sc_compose_reports::ReportsSmokeOptions {
            fixture: "fixture.j2".into(),
            vars: "vars.json".into(),
            archive: false,
            allowed_roots: Vec::new(),
            skipped_roots: vec![sc_composer::SkippedRoot {
                name: "blocked".to_owned(),
                reason: "configured directory is absent".to_owned(),
            }],
            root_labels: BTreeMap::new(),
        },
        &mut sc_composer::NoopObserver,
    )
    .unwrap_err();
    assert_eq!(error.code(), sc_composer::codes::ERR_INCLUDE_ESCAPE);
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(
        document["details"]["skipped_roots"],
        serde_json::json!([
            {"name": "blocked", "reason": "configured directory is absent"}
        ])
    );
}
