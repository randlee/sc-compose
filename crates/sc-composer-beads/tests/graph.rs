//! Graph protocol and fail-closed behavior with an injectable bd runner.
use sc_composer_beads::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
const COOKED: &str =
    r#"{"formula":"sample","type":"workflow","steps":[{"id":"build","title":"Build"}]}"#;

#[cfg(windows)]
fn public_path(path: &Path) -> PathBuf {
    let value = path.to_string_lossy();
    PathBuf::from(value.strip_prefix("\\\\?\\").unwrap_or(value.as_ref()))
}

#[cfg(not(windows))]
fn public_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}

struct Workspace {
    root: PathBuf,
    req: BeadComposeRequest,
}
impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
impl Workspace {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "sc-graph-fake-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).expect("root");
        let root = fs::canonicalize(root).expect("canonical root");
        let template = root.join("sample.formula.toml.j2");
        fs::write(&template, "formula = \"sample\"\n").expect("template");
        Self {
            req: BeadComposeRequest {
                allowed_roots: Vec::new(),
                schema: BEADS_SCHEMA_V1.into(),
                operation: BeadOperation::PreviewAttach,
                working_directory: root.clone(),
                template,
                rendered_formula: root.join("sample.formula.toml"),
                compose_variables: serde_json::Map::new(),
                formula_name: Some(
                    sc_composer_beads::FormulaName::new("sample").expect("formula name"),
                ),
                bead_variables: BTreeMap::new(),
                bd_executable: Some(PathBuf::from("fake-bd")),
                pour_authorization: Some(PourAuthorization::CreatePersistentBeads),
                parent: Some(BeadId::new("proj-1").expect("parent")),
                ref_: Some(GraphRef::new("chain").expect("ref")),
                relations: Vec::new(),
            },
            root,
        }
    }
    fn run(&self, runner: &FakeRunner) -> BeadComposeReceipt {
        sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
            &self.req,
            &sc_composer_beads::BeadExecutionOptions::default(),
            runner,
        ))
        .map(|outcome| outcome.receipt)
        .expect("request")
    }
    fn plan(&self) -> Value {
        serde_json::from_slice(
            &fs::read(self.req.rendered_formula.with_extension("toml.graph.json"))
                .expect("plan file"),
        )
        .expect("plan JSON")
    }
}
struct FakeRunner {
    outputs: Mutex<VecDeque<io::Result<ProcessOutput>>>,
    calls: Mutex<Vec<CommandSpec>>,
}
impl FakeRunner {
    fn new(outputs: impl IntoIterator<Item = ProcessOutput>) -> Self {
        Self {
            outputs: Mutex::new(outputs.into_iter().map(Ok).collect()),
            calls: Mutex::new(Vec::new()),
        }
    }
    fn calls(&self) -> Vec<CommandSpec> {
        self.calls.lock().expect("calls").clone()
    }

    fn with_results(outputs: impl IntoIterator<Item = io::Result<ProcessOutput>>) -> Self {
        Self {
            outputs: Mutex::new(outputs.into_iter().collect()),
            calls: Mutex::new(Vec::new()),
        }
    }
}
impl ProcessRunner for FakeRunner {
    fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
        self.calls.lock().expect("calls").push(spec.clone());
        self.outputs
            .lock()
            .expect("outputs")
            .pop_front()
            .expect("unexpected bd call")
    }
}
fn out(status: Option<i32>, stdout: &str) -> ProcessOutput {
    ProcessOutput {
        exit_status: status,
        stdout: stdout.into(),
        stderr: String::new(),
        elapsed: Duration::ZERO,
    }
}
fn ok(s: &str) -> ProcessOutput {
    out(Some(0), s)
}
fn parent() -> ProcessOutput {
    ok(r#"[{"id":"proj-1"}]"#)
}
fn refused(r: &BeadComposeReceipt, code: &str, stage: BeadStage) {
    assert_eq!(
        r.outcome,
        BeadOutcome::Refused { code: code.into() },
        "{r:#?}"
    );
    assert_eq!(r.stages.last().expect("stage").stage, stage);
}

fn failed(r: &BeadComposeReceipt, code: &str, stage: BeadStage) {
    assert_eq!(
        r.outcome,
        BeadOutcome::Failed { code: code.into() },
        "{r:#?}"
    );
    assert_eq!(r.stages.last().expect("stage").stage, stage);
}
fn assert_read_only(runner: &FakeRunner) {
    assert!(
        runner
            .calls()
            .iter()
            .all(|c| matches!(c.args[0].as_str(), "cook" | "show" | "dep" | "where"))
    );
}

#[test]
fn attach_preview_and_apply_have_only_the_authorized_argv() {
    let mut w = Workspace::new();
    for (operation, preview) in [
        (BeadOperation::PreviewAttach, true),
        (BeadOperation::Attach, false),
    ] {
        w.req.operation = operation;
        let runner = FakeRunner::new([
            ok(COOKED),
            parent(),
            ok(if preview {
                "{}"
            } else {
                r#"{"ids":{"build":"proj-1.chain-build"}}"#
            }),
        ]);
        let r = w.run(&runner);
        assert_eq!(r.outcome, BeadOutcome::Succeeded, "{r:#?}");
        let calls = runner.calls();
        assert_eq!(calls.len(), 3);
        assert_eq!(
            calls[0].args,
            vec!["cook".into(), calls[0].args[1].clone(), "--json".into()]
        );
        assert_eq!(
            calls[1].args,
            ["show", "--json", "--", "proj-1", "proj-1.chain-build"]
        );
        let mut expected = vec!["create".into(), "--graph".into(), calls[2].args[2].clone()];
        if preview {
            expected.push("--dry-run".into());
        }
        expected.push("--json".into());
        assert_eq!(calls[2].args, expected);
        for (input, suffix) in [(&calls[0].args[1], "toml"), (&calls[2].args[2], "json")] {
            let input = std::path::Path::new(input);
            assert_eq!(input.parent().map(public_path), Some(public_path(&w.root)));
            assert_eq!(input.extension().and_then(|ext| ext.to_str()), Some(suffix));
            assert!(
                input
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(".sc-compose-input-")
            );
            assert!(
                !input.exists(),
                "private inputs must be removed or published"
            );
        }
        assert!(
            calls[0].args[1].ends_with(".formula.toml"),
            "bd's TOML parser requires the full suffix"
        );
        assert_ne!(calls[0].args[1], w.req.rendered_formula.to_string_lossy());
        assert_ne!(
            calls[2].args[2],
            format!("{}.graph.json", w.req.rendered_formula.display())
        );
        let plan = w.plan();
        assert_eq!(plan["nodes"][0]["parent_id"], "proj-1");
        assert_eq!(
            plan["nodes"][0]["metadata"][PROVENANCE_KEY]["step"],
            "build"
        );
    }
}

#[test]
fn attach_preview_expands_formula_relation_sidecar() {
    let mut w = Workspace::new();
    let cooked = r#"{"formula":"sample","type":"workflow","steps":[{"id":"build","title":"Build"},{"id":"verify","title":"Verify"}]}"#;
    fs::write(
        w.root.join("sample.relations.json"),
        r#"{"relations":[{"from":"step:{each}","to":"step:build","type":"related","each":"review_steps"}]}"#,
    )
    .expect("relation sidecar");
    w.req
        .compose_variables
        .insert("review_steps".into(), json!(["verify"]));
    let seed = FakeRunner::new([ok(cooked), parent(), ok("[]"), ok("[]")]);
    assert_eq!(w.run(&seed).outcome, BeadOutcome::Succeeded);
    let plan = w.plan();
    let beads = json!([
        {"id":"proj-1"},
        {"id":"proj-1.chain-build","status":"closed","notes":"keep","metadata":plan["nodes"][0]["metadata"]},
        {"id":"proj-1.chain-verify","status":"open","notes":"keep","metadata":plan["nodes"][1]["metadata"]}
    ])
    .to_string();
    let runner = FakeRunner::new([ok(cooked), ok(&beads), ok("[]"), ok("[]")]);

    let receipt = w.run(&runner);

    assert_eq!(receipt.outcome, BeadOutcome::Succeeded, "{receipt:#?}");
    assert!(receipt.graph.unwrap().edges.iter().any(|edge| {
        edge.kind == GraphDependencyType::Known(BeadDependencyType::Related)
            && edge.from.to_string() == "proj-1.chain-verify"
            && edge.to.to_string() == "proj-1.chain-build"
    }));
    let calls = runner.calls();
    assert_eq!(calls.len(), 4);
    assert_read_only(&runner);
}

#[test]
fn sidecar_option_required_is_a_request_error_before_running_bd() {
    let w = Workspace::new();
    fs::write(
        w.root.join("sample.relations.json"),
        r#"{"options":{"A":{"relations":[]}}}"#,
    )
    .expect("relation sidecar");
    let runner = FakeRunner::new([]);

    let error = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
        &w.req,
        &sc_composer_beads::BeadExecutionOptions::default(),
        &runner,
    ))
    .map(|outcome| outcome.receipt)
    .expect_err("option selector is required");

    assert_eq!(error.code(), "BEADS_RELATION_RULE_INVALID");
    assert_eq!(error.class(), BeadErrorClass::Request);
    assert_eq!(
        serde_json::to_value(&error).unwrap()["details"]["reason"],
        "option_required"
    );
    assert!(runner.calls().is_empty());
}

#[test]
fn malformed_relation_sidecars_refuse_before_running_bd() {
    for contents in [
        "{",
        r#"{"relations":[{"from":"step:a","to":"step:b","type":"unknown"}]}"#,
    ] {
        let w = Workspace::new();
        fs::write(w.root.join("sample.relations.json"), contents).expect("relation sidecar");
        let runner = FakeRunner::new([]);

        let error = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
            &w.req,
            &sc_composer_beads::BeadExecutionOptions::default(),
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("malformed sidecar is a request error");

        assert_eq!(error.code(), "BEADS_RELATION_RULE_INVALID");
        assert_eq!(error.class(), BeadErrorClass::Request);
        assert_eq!(
            serde_json::to_value(error).unwrap()["details"]["reason"],
            "sidecar_invalid"
        );
        assert!(runner.calls().is_empty());
    }
}

#[cfg(unix)]
#[test]
fn out_of_root_relation_sidecar_uses_template_path_refusal_before_bd() {
    let w = Workspace::new();
    let outside = tempfile::tempdir().expect("outside root");
    let target = outside.path().join("external.relations.json");
    fs::write(&target, r#"{"relations":[]}"#).expect("external sidecar");
    let canonical_target = fs::canonicalize(&target).expect("canonical sidecar");
    std::os::unix::fs::symlink(&target, w.root.join("sample.relations.json")).expect("symlink");
    let runner = FakeRunner::new([]);

    let error = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
        &w.req,
        &sc_composer_beads::BeadExecutionOptions::default(),
        &runner,
    ))
    .map(|outcome| outcome.receipt)
    .expect_err("out-of-root sidecar is a path refusal");

    assert_eq!(
        error.code(),
        BeadComposeError::TEMPLATE_OUTSIDE_WORKING_DIR_CODE
    );
    assert_eq!(error.class(), BeadErrorClass::Request);
    assert!(runner.calls().is_empty());
    assert!(matches!(
        error,
        BeadComposeError::TemplateOutsideWorkingDirectory { path } if path == canonical_target
    ));
}
#[test]
fn request_shape_and_authorization_fail_before_render_or_bd() {
    for case in 0..7 {
        let mut w = Workspace::new();
        match case {
            0 => w.req.parent = None,
            1 => w.req.ref_ = None,
            2 => {
                w.req.bead_variables.insert("var".into(), "value".into());
            }
            3 => w.req.operation = BeadOperation::Render,
            4 => {
                w.req.operation = BeadOperation::Pour;
                w.req.parent = None;
            }
            5 | 6 => {
                w.req.operation = if case == 5 {
                    BeadOperation::Render
                } else {
                    BeadOperation::Validate
                };
                w.req.parent = None;
                w.req.ref_ = None;
                w.req.relations = serde_json::from_value(
                    json!([{"from":"step:build","to":"bead:proj-2","type":"related"}]),
                )
                .expect("relation");
            }
            _ => unreachable!(),
        }
        let runner = FakeRunner::new([]);
        let err = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
            &w.req,
            &BeadExecutionOptions {
                render_by: BeadRenderBy::Bd,
                strict: false,
            },
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("shape refused");
        assert_eq!(err.code(), "BEADS_REQUEST_DESERIALIZATION_FAILED");

        assert!(runner.calls().is_empty());
        assert!(!w.req.rendered_formula.exists());
    }
    let mut w = Workspace::new();
    w.req.operation = BeadOperation::Attach;
    w.req.pour_authorization = None;
    assert_eq!(
        sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
            &w.req,
            &sc_composer_beads::BeadExecutionOptions::default(),
            &FakeRunner::new([])
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("authorization")
        .code(),
        "BEADS_POUR_AUTH_REQUIRED"
    );
}

#[test]
fn cook_parse_failure_keeps_the_parser_cause() {
    let w = Workspace::new();
    let runner = FakeRunner::new([ok("not-json")]);

    let receipt = w.run(&runner);

    failed(&receipt, "BEADS_COOK_FAILED", BeadStage::Validate);
}

#[test]
fn graph_read_parse_failure_keeps_the_parser_cause() {
    let w = Workspace::new();
    let runner = FakeRunner::new([ok(COOKED), ok("not-json")]);

    let receipt = w.run(&runner);

    failed(
        &receipt,
        "BEADS_GRAPH_READ_FAILED",
        BeadStage::PreviewAttach,
    );
}

#[test]
fn graph_apply_parse_failure_keeps_the_parser_cause() {
    let mut w = Workspace::new();
    w.req.operation = BeadOperation::Attach;
    let runner = FakeRunner::new([ok(COOKED), parent(), ok("not-json")]);

    let receipt = w.run(&runner);

    failed(&receipt, "BEADS_GRAPH_APPLY_UNCONFIRMED", BeadStage::Attach);
}
#[test]
fn scope_mismatch_precedes_every_bd_call() {
    for field in [
        sc_composer_beads::GraphIdField::Parent,
        sc_composer_beads::GraphIdField::Ref,
    ] {
        let mut w = Workspace::new();
        w.req
            .compose_variables
            .insert(field.to_string(), json!("other"));
        let runner = FakeRunner::new([]);
        let receipt = w.run(&runner);
        refused(&receipt, "BEADS_GRAPH_SCOPE_MISMATCH", BeadStage::Validate);
        assert!(runner.calls().is_empty());
    }
}
#[test]
fn parent_absence_is_distinct_from_read_failure() {
    for missing in [
        ok("[]"),
        out(
            Some(1),
            r#"{"error":"no issues found matching the provided IDs"}"#,
        ),
    ] {
        let w = Workspace::new();
        let runner = FakeRunner::new([ok(COOKED), missing]);
        refused(
            &w.run(&runner),
            "BEADS_GRAPH_PARENT_NOT_FOUND",
            BeadStage::PreviewAttach,
        );
        assert_read_only(&runner);
    }
    for read in [
        ok("{}"),
        ok("not JSON"),
        out(Some(1), r#"{"error":"permission denied"}"#),
        out(
            Some(2),
            r#"{"error":"no issues found matching the provided IDs"}"#,
        ),
        out(None, ""),
    ] {
        let w = Workspace::new();
        let runner = FakeRunner::new([ok(COOKED), read]);
        failed(
            &w.run(&runner),
            "BEADS_GRAPH_READ_FAILED",
            BeadStage::PreviewAttach,
        );
        assert_read_only(&runner);
    }
}
#[test]
fn ownership_conflicts_refuse_without_a_plan_write() {
    for (rows, _) in [
        (
            r#"[{"id":"proj-1"},{"id":"proj-1.chain-build","metadata":{}}]"#,
            "not_owned",
        ),
        (
            r#"[{"id":"proj-1"},{"id":"proj-1.chain-build","metadata":{"sc_compose_graph":{}}}]"#,
            "provenance_differs",
        ),
    ] {
        let w = Workspace::new();
        let runner = FakeRunner::new([ok(COOKED), ok(rows)]);
        refused(
            &w.run(&runner),
            "BEADS_GRAPH_CONFLICT",
            BeadStage::PreviewAttach,
        );
        assert_read_only(&runner);
        assert!(
            !w.req
                .rendered_formula
                .with_extension("toml.graph.json")
                .exists()
        );
    }
}
fn existing(w: &Workspace) -> String {
    let preview = FakeRunner::new([ok(COOKED), parent(), ok("{}")]);
    assert_eq!(w.run(&preview).outcome, BeadOutcome::Succeeded);
    let metadata = w.plan()["nodes"][0]["metadata"].clone();
    json!([{"id":"proj-1"},{"id":"proj-1.chain-build","status":"closed","notes":"keep","metadata":metadata}]).to_string()
}

fn existing_bd_owned(w: &Workspace) -> String {
    let preview = FakeRunner::new([ok(COOKED), parent(), ok("{}")]);
    let receipt = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
        &w.req,
        &BeadExecutionOptions {
            render_by: BeadRenderBy::Bd,
            strict: false,
        },
        &preview,
    ))
    .map(|outcome| outcome.receipt)
    .unwrap();
    assert_eq!(receipt.outcome, BeadOutcome::Succeeded);
    let metadata = w.plan()["nodes"][0]["metadata"].clone();
    json!([{"id":"proj-1"},{"id":"proj-1.chain-build","status":"closed","notes":"keep","metadata":metadata}]).to_string()
}
#[test]
fn edge_conflict_missing_edge_and_noop_preserve_the_prior_plan() {
    for (deps, code) in [
        (
            r#"[{"id":"proj-1","dependency_type":"blocks"}]"#,
            Some("BEADS_GRAPH_EDGE_CONFLICT"),
        ),
        ("[]", Some("BEADS_GRAPH_EDGE_MISSING")),
        (
            r#"[{"id":"proj-1","dependency_type":"parent-child"}]"#,
            None,
        ),
    ] {
        let w = Workspace::new();
        let rows = existing_bd_owned(&w);
        let before = w.plan();
        let mut dependencies = ok(deps);
        dependencies.stderr = "unrelated bd dep add forged source --type blocks".into();
        let runner = FakeRunner::new([ok(COOKED), ok(&rows), dependencies]);
        let r = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
            &w.req,
            &BeadExecutionOptions {
                render_by: BeadRenderBy::Bd,
                strict: false,
            },
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .unwrap();
        if code == Some("BEADS_GRAPH_EDGE_MISSING") {
            assert_eq!(
                r.missing_edges,
                vec![MissingEdge {
                    from: BeadId::new("proj-1.chain-build").expect("child"),
                    to: BeadId::new("proj-1").expect("parent"),
                    kind: GraphDependencyType::ParentChild,
                }]
            );
        } else {
            assert!(r.missing_edges.is_empty());
        }
        if let Some(code) = code {
            refused(&r, code, BeadStage::PreviewAttach);
        } else {
            assert_eq!(r.outcome, BeadOutcome::Succeeded);
            assert!(r.graph.expect("graph").plan_path.is_none());
        }
        assert_read_only(&runner);
        assert_eq!(w.plan(), before);
        assert_eq!(
            runner.calls()[2].args,
            ["dep", "list", "--json", "--", "proj-1.chain-build"]
        );
    }
}

#[test]
fn advanced_missing_edge_is_added_by_dep_add_after_a_read_only_preview() {
    let mut w = Workspace::new();
    let rows = existing(&w);
    let preview_runner = FakeRunner::new([ok(COOKED), ok(&rows), ok("[]")]);
    let preview = w.run(&preview_runner);
    assert_eq!(preview.outcome, BeadOutcome::Succeeded);
    assert!(
        preview
            .graph
            .unwrap()
            .edges
            .iter()
            .any(|edge| edge.action == BeadEdgeAction::Add)
    );
    assert_read_only(&preview_runner);
    w.req.operation = BeadOperation::Attach;
    let runner = FakeRunner::new([ok(COOKED), ok(&rows), ok("[]"), ok("")]);
    let receipt = w.run(&runner);
    assert_eq!(receipt.outcome, BeadOutcome::Succeeded, "{receipt:#?}");
    let graph = receipt.graph.expect("graph");
    assert!(graph.edges.iter().any(|edge| {
        edge.action == BeadEdgeAction::Added && edge.kind == GraphDependencyType::ParentChild
    }));
    assert!(
        graph
            .nodes
            .iter()
            .all(|node| node.action == BeadNodeAction::Existing),
        "an edge-only repair neither creates nor updates a node"
    );
    let calls = runner.calls();
    assert_eq!(calls.len(), 4, "cook, show, dep list, one dep add");
    assert_eq!(
        calls[3].args,
        [
            "dep",
            "add",
            "--type",
            "parent-child",
            "--",
            "proj-1.chain-build",
            "proj-1"
        ]
    );
    assert!(
        calls.iter().all(|call| call.args[0] != "create"),
        "no node was missing, so nothing is created"
    );
}

#[test]
fn advanced_provenance_v2_ignores_graph_revision_but_rejects_changed_node() {
    let w = Workspace::new();
    let rows = existing(&w);
    let metadata = w.plan()["nodes"][0]["metadata"][PROVENANCE_KEY].clone();
    assert_eq!(metadata["v"], 2);
    assert!(metadata["node_definition"].as_str().is_some());
    fs::write(
        &w.req.template,
        "formula = \"sample\"\n# changed graph source\n",
    )
    .unwrap();
    let runner = FakeRunner::new([
        ok(COOKED),
        ok(&rows),
        ok(r#"[{"id":"proj-1","dependency_type":"parent-child"}]"#),
    ]);
    let replay = w.run(&runner);
    assert_eq!(replay.outcome, BeadOutcome::Succeeded, "{replay:#?}");
    assert_read_only(&runner);

    let changed =
        r#"{"formula":"sample","type":"workflow","steps":[{"id":"build","title":"Changed"}]}"#;
    let runner = FakeRunner::new([ok(changed), ok(&rows)]);
    let refused = w.run(&runner);
    assert_eq!(
        refused.outcome,
        BeadOutcome::Refused {
            code: "BEADS_GRAPH_CONFLICT".into()
        }
    );
    assert_read_only(&runner);
}

#[test]
fn advanced_v1_ownership_without_creation_proof_refuses_before_mutation() {
    let mut w = Workspace::new();
    let rows = existing_bd_owned(&w);
    w.req.operation = BeadOperation::Attach;
    let runner = FakeRunner::new([ok(COOKED), ok(&rows)]);
    let receipt = w.run(&runner);
    assert_eq!(
        receipt.outcome,
        BeadOutcome::Refused {
            code: "BEADS_GRAPH_CONFLICT".into()
        }
    );
    assert_read_only(&runner);
}

#[test]
fn advanced_new_optional_node_previews_then_applies_beside_existing_nodes() {
    let mut w = Workspace::new();
    let rows = existing(&w);
    fs::write(
        &w.req.template,
        "formula = \"sample\"\n# optional node enabled\n",
    )
    .unwrap();
    let enabled = r#"{"formula":"sample","type":"workflow","steps":[{"id":"build","title":"Build"},{"id":"verify","title":"Verify","needs":["build"]}]}"#;
    let parent_edge = r#"[{"id":"proj-1","dependency_type":"parent-child"}]"#;
    let preview_runner = FakeRunner::new([ok(enabled), ok(&rows), ok(parent_edge), ok("{}")]);
    let preview = w.run(&preview_runner);
    assert_eq!(preview.outcome, BeadOutcome::Succeeded, "{preview:#?}");
    let graph = preview.graph.unwrap();
    assert!(graph.nodes.iter().any(|node| {
        node.step
            .as_ref()
            .is_some_and(|step| step.as_str() == "build")
            && node.action == BeadNodeAction::Existing
    }));
    assert!(graph.nodes.iter().any(|node| {
        node.step
            .as_ref()
            .is_some_and(|step| step.as_str() == "verify")
            && node.action == BeadNodeAction::Create
    }));
    assert!(
        preview_runner
            .calls()
            .iter()
            .all(|call| call.args[0] != "create" || call.args.iter().any(|arg| arg == "--dry-run"))
    );

    w.req.operation = BeadOperation::Attach;
    let apply_runner = FakeRunner::new([
        ok(enabled),
        ok(&rows),
        ok(parent_edge),
        ok(r#"{"ids":{"verify":"proj-1.chain-verify"}}"#),
    ]);
    let receipt = w.run(&apply_runner);
    assert_eq!(receipt.outcome, BeadOutcome::Succeeded, "{receipt:#?}");
    let graph = receipt.graph.unwrap();
    let action_of = |name: &str| {
        graph
            .nodes
            .iter()
            .find(|node| node.step.as_ref().is_some_and(|step| step.as_str() == name))
            .map(|node| node.action)
    };
    assert_eq!(action_of("build"), Some(BeadNodeAction::Existing));
    assert_eq!(action_of("verify"), Some(BeadNodeAction::Created));
    let calls = apply_runner.calls();
    let create = calls.last().unwrap();
    assert_eq!(create.args[0], "create");
    assert!(!create.args.iter().any(|arg| arg == "--dry-run"));
    let plan = w.plan();
    assert_eq!(
        plan["nodes"].as_array().unwrap().len(),
        1,
        "only the new node"
    );
    assert_eq!(plan["nodes"][0]["id"], "proj-1.chain-verify");
    assert_eq!(
        plan["edges"],
        json!([{"from_key":"verify","to_id":"proj-1.chain-build","type":"blocks"}])
    );
}
#[test]
fn apply_failure_is_failed_at_the_apply_stage() {
    let mut w = Workspace::new();
    w.req.operation = BeadOperation::Attach;
    let runner = FakeRunner::new([ok(COOKED), parent(), out(Some(1), "")]);
    failed(
        &w.run(&runner),
        "BEADS_GRAPH_APPLY_FAILED",
        BeadStage::Attach,
    );
    assert_eq!(
        runner
            .calls()
            .iter()
            .filter(|c| c.args[0] == "create")
            .count(),
        1
    );
}

#[test]
fn unavailable_bd_on_attach_returns_the_phase_r_error() {
    let w = Workspace::new();
    let runner =
        FakeRunner::with_results([Err(io::Error::new(io::ErrorKind::NotFound, "bd not found"))]);

    let error = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
        &w.req,
        &sc_composer_beads::BeadExecutionOptions::default(),
        &runner,
    ))
    .map(|outcome| outcome.receipt)
    .expect_err("unavailable bd must be a typed error");

    assert!(matches!(
        error,
        BeadComposeError::BdUnavailable { ref executable } if executable == &PathBuf::from("fake-bd")
    ));
    assert_eq!(runner.calls().len(), 1);
}

#[test]
fn read_and_apply_launch_errors_preserve_invoke_classification() {
    let w = Workspace::new();
    let read_runner = FakeRunner::with_results([
        Ok(ok(COOKED)),
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "argument cannot be represented",
        )),
    ]);
    let read_error = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
        &w.req,
        &sc_composer_beads::BeadExecutionOptions::default(),
        &read_runner,
    ))
    .map(|outcome| outcome.receipt)
    .expect_err("read launch error must be a typed error");
    assert!(matches!(
        read_error,
        BeadComposeError::ProcessArgumentInvalid { ref executable, .. }
            if executable == &PathBuf::from("fake-bd")
    ));

    let mut w = Workspace::new();
    w.req.operation = BeadOperation::Attach;
    let apply_runner = FakeRunner::with_results([
        Ok(ok(COOKED)),
        Ok(parent()),
        Err(io::Error::other(
            "sc-composer-beads process output limit exceeded",
        )),
    ]);
    let apply_error = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
        &w.req,
        &sc_composer_beads::BeadExecutionOptions::default(),
        &apply_runner,
    ))
    .map(|outcome| outcome.receipt)
    .expect_err("apply launch error must be a typed error");
    assert!(matches!(
        apply_error,
        BeadComposeError::ProcessOutputLimitExceeded {
            stage: BeadStage::Attach,
            limit_bytes: sc_composer_beads::runner::PROCESS_OUTPUT_LIMIT_BYTES,
        }
    ));
}
#[test]
fn invalid_relations_refuse_before_reading_beads() {
    for (relation, _) in [
        (
            json!({"from":"step:absent","to":"step:build","type":"blocks"}),
            "unknown_step",
        ),
        (
            json!({"from":"step:build","to":"step:build","type":"blocks"}),
            "self_edge",
        ),
        (
            json!({"from":"bead:proj-2","to":"bead:proj-3","type":"related"}),
            "no_step",
        ),
        (
            json!({"from":"bead:proj-1","to":"bead:proj-2","type":"related"}),
            "no_step",
        ),
        (
            json!({"from":"step:build","to":"bead:proj-1","type":"related"}),
            "parent_pair",
        ),
    ] {
        let mut w = Workspace::new();
        w.req.relations = serde_json::from_value(json!([relation])).expect("relation");
        let runner = FakeRunner::new([ok(COOKED)]);
        refused(
            &w.run(&runner),
            "BEADS_GRAPH_RELATION_INVALID",
            BeadStage::Validate,
        );
        assert_eq!(runner.calls().len(), 1);
    }
    let mut w = Workspace::new();
    w.req.relations = serde_json::from_value(json!([
        {"from":"step:build","to":"bead:proj-2","type":"related"},
        {"from":"step:build","to":"bead:proj-2","type":"related"}
    ]))
    .expect("duplicate relations");
    let runner = FakeRunner::new([ok(COOKED)]);
    refused(
        &w.run(&runner),
        "BEADS_GRAPH_RELATION_INVALID",
        BeadStage::Validate,
    );
    assert_eq!(runner.calls().len(), 1);
    let mut w = Workspace::new();
    w.req.relations =
        serde_json::from_value(json!([{"from":"step:build","to":"bead:proj-2","type":"related"}]))
            .expect("relation");
    let runner = FakeRunner::new([ok(COOKED), parent()]);
    refused(
        &w.run(&runner),
        "BEADS_GRAPH_RELATION_INVALID",
        BeadStage::PreviewAttach,
    );
}
#[test]
fn each_captured_grammar_row_is_checked_at_validate_with_its_reason() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/beads/graph");
    let index: Value =
        serde_json::from_slice(&fs::read(root.join("captures.json")).expect("index"))
            .expect("JSON");
    for case in index["cases"].as_array().expect("cases") {
        let mut w = Workspace::new();
        let name = case["name"].as_str().expect("name");
        if name == "bead_variables_set" {
            continue;
        } // attach's request-shape refusal tested separately; graph pour below.
        let capture: Value = serde_json::from_slice(
            &fs::read(root.join(case["capture"].as_str().expect("capture"))).expect("capture file"),
        )
        .expect("JSON");
        let mut cooked = capture["stdout"].as_str().expect("stdout").to_owned();
        // Unknown keys are dropped by bd; inject a future parsed field explicitly.
        if name == "unknown_top" || name == "unknown_step" {
            let mut v: Value = serde_json::from_str(&cooked).expect("cooked");
            if name == "unknown_top" {
                v["future"] = json!(true);
            } else {
                v["steps"][0]["future"] = json!(true);
            }
            cooked = v.to_string();
        }
        let status = i32::try_from(capture["exit_status"].as_i64().expect("status")).expect("i32");
        let accepted = matches!(
            name,
            "allowed_top" | "allowed_step" | "needs_depends_on" | "extends"
        );
        w.req.formula_name = Some(sc_composer_beads::FormulaName::new(name).expect("formula name"));
        let mut outputs = vec![out(Some(status), &cooked)];
        if accepted {
            outputs.extend([parent(), ok("{}")]);
        }
        let runner = FakeRunner::new(outputs);
        let r = w.run(&runner);
        if status != 0 {
            failed(&r, "BEADS_COOK_FAILED", BeadStage::Validate);
        } else if accepted {
            assert_eq!(r.outcome, BeadOutcome::Succeeded, "{name}: {r:#?}");
        } else {
            if matches!(name, "loop" | "expand") {
                refused(&r, "BEADS_GRAPH_ID_INVALID", BeadStage::Validate);
            } else {
                match name {
                    "vars_declared" => "vars_declared",
                    "template" | "compose" | "advice" | "pointcuts" | "other_type" => "composition",
                    "unknown_top" | "unknown_step" => "unknown_key",
                    "children" | "expand_vars" | "condition" | "gate" | "on_complete"
                    | "waits_for" => "step_construct",
                    "reserved_metadata" => "reserved_metadata",
                    "label_comma" => "label_comma",
                    "no_steps" => "step_graph",
                    _ => unreachable!("unexpected successful capture: {name}"),
                };
                refused(&r, "BEADS_GRAPH_FORMULA_UNSUPPORTED", BeadStage::Validate);
            }
            assert_read_only(&runner);
        }
    }
}
#[test]
fn graph_pour_forbids_runtime_variables_and_registry_pour_forbids_relations() {
    let mut w = Workspace::new();
    fs::create_dir_all(w.root.join(".beads/formulas")).expect("registry");
    w.req.operation = BeadOperation::PreviewPour;
    w.req.parent = None;
    w.req.ref_ = None;
    w.req
        .bead_variables
        .insert("runtime".into(), "value".into());
    let where_output = json!({"path":w.root.join(".beads")}).to_string();
    let runner = FakeRunner::new([ok("{}"), ok(&where_output), ok(COOKED)]);
    refused(
        &sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
            &w.req,
            &BeadExecutionOptions {
                render_by: BeadRenderBy::Bd,
                strict: false,
            },
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .expect("bd-owned request"),
        "BEADS_GRAPH_FORMULA_UNSUPPORTED",
        BeadStage::PreviewPour,
    );
    assert_read_only(&runner);
    w.req.bead_variables.clear();
    w.req.rendered_formula = w.root.join(".beads/formulas/sample.formula.toml");
    w.req.relations =
        serde_json::from_value(json!([{"from":"step:build","to":"bead:proj-2","type":"related"}]))
            .expect("relation");
    let runner = FakeRunner::new([ok("{}"), ok(&where_output)]);
    refused(
        &w.run(&runner),
        "BEADS_GRAPH_RELATION_INVALID",
        BeadStage::PreviewPour,
    );
    assert_read_only(&runner);
}

#[test]
fn advanced_attach_preserves_literal_bead_inputs_without_bd_vars() {
    let mut w = Workspace::new();
    fs::write(
        &w.req.template,
        "formula = \"sample\"\ntitle = \"{{ title }}\"\n",
    )
    .unwrap();
    w.req
        .bead_variables
        .insert("title".into(), "{{ literal }}".into());
    let runner = FakeRunner::new([ok(COOKED), parent(), ok("{}")]);
    let receipt = w.run(&runner);
    assert_eq!(receipt.outcome, BeadOutcome::Succeeded);
    assert!(
        fs::read_to_string(&w.req.rendered_formula)
            .unwrap()
            .contains("{{ literal }}")
    );
    assert!(
        runner
            .calls()
            .iter()
            .all(|call| !call.args.iter().any(|arg| arg == "--var"))
    );
}

#[test]
fn advanced_transport_renders_conditions_and_preserves_literal_delimiters() {
    struct Capture<'a> {
        inner: &'a FakeRunner,
        formula: Mutex<String>,
    }
    impl ProcessRunner for Capture<'_> {
        fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
            if spec.args.first().is_some_and(|arg| arg == "cook") {
                *self.formula.lock().unwrap() = fs::read_to_string(&spec.args[1])?;
            }
            self.inner.run(spec)
        }
    }
    let mut w = Workspace::new();
    fs::write(&w.req.template, "formula = \"sample\"\n{% if enabled %}{% for item in items %}title = \"{{ item }} {{ literal }}\"\n{% endfor %}{% endif %}{# comment #}\n").unwrap();
    w.req
        .compose_variables
        .insert("enabled".into(), json!(true));
    w.req
        .compose_variables
        .insert("items".into(), json!(["one", "two"]));
    w.req
        .bead_variables
        .insert("literal".into(), "{{ data }} {% raw %}".into());
    let fake = FakeRunner::new([ok(COOKED), parent(), ok("{}")]);
    let runner = Capture {
        inner: &fake,
        formula: Mutex::new(String::new()),
    };
    let receipt = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
        &w.req,
        &sc_composer_beads::BeadExecutionOptions::default(),
        &runner,
    ))
    .map(|outcome| outcome.receipt)
    .unwrap();
    assert_eq!(receipt.outcome, BeadOutcome::Succeeded);
    let formula = runner.formula.lock().unwrap();
    assert!(formula.contains("one {{ data }} {% raw %}"));
    assert!(formula.contains("two {{ data }} {% raw %}"));
    assert!(
        !formula.contains("{% for")
            && !formula.contains("{% if")
            && !formula.contains("{# comment")
    );
    assert!(
        fake.calls()
            .iter()
            .all(|call| !call.args.iter().any(|arg| arg == "--var"))
    );
}

#[test]
fn graph_plan_symlink_is_refused_without_touching_target() {
    #[cfg(unix)]
    {
        let w = Workspace::new();
        let target = w.root.join("keep");
        fs::write(&target, "unchanged").expect("target");
        std::os::unix::fs::symlink(
            &target,
            w.req.rendered_formula.with_extension("toml.graph.json"),
        )
        .expect("symlink");
        let runner = FakeRunner::new([]);
        refused(
            &w.run(&runner),
            "BEADS_OUTPUT_PATH_INVALID",
            BeadStage::PreviewAttach,
        );
        assert_eq!(fs::read_to_string(target).expect("target"), "unchanged");
        assert!(runner.calls().is_empty());
    }
}

#[test]
fn graph_plan_directory_is_refused_before_bd() {
    let w = Workspace::new();
    let plan = w.req.rendered_formula.with_extension("toml.graph.json");
    fs::create_dir(&plan).expect("blocked graph plan");
    let runner = FakeRunner::new([]);
    let receipt = w.run(&runner);
    refused(
        &receipt,
        "BEADS_OUTPUT_PATH_INVALID",
        BeadStage::PreviewAttach,
    );
    assert!(plan.is_dir());
    assert!(runner.calls().is_empty());
}

#[test]
fn output_diagnostics_distinguish_graph_plan_from_rendered_formula() {
    let path = PathBuf::from("example.graph.json");
    let graph = BeadComposeError::GraphPlanPathInvalid {
        path: path.clone(),
        rule: "blocked".into(),
    };
    let rendered = BeadComposeError::OutputPathInvalid {
        path,
        rule: "blocked".into(),
    };
    let graph_json = serde_json::to_value(&graph).unwrap();
    let rendered_json = serde_json::to_value(&rendered).unwrap();
    assert_eq!(graph_json["details"]["field"], "graph_plan");
    assert_eq!(rendered_json["details"]["field"], "rendered_formula");
    assert_eq!(graph.code(), rendered.code());
}

#[test]
fn applied_pour_keeps_external_ids_distinct_from_step_and_root_names() {
    let mut w = Workspace::new();
    w.req.operation = BeadOperation::Pour;
    w.req.parent = None;
    w.req.ref_ = None;
    w.req.relations = serde_json::from_value(json!([
        {"from":"step:build","to":"bead:_root","type":"related"},
        {"from":"bead:step:build","to":"step:build","type":"validates"}
    ]))
    .expect("relations");
    let registry = w.root.join(".beads");
    fs::create_dir(&registry).expect("registry");
    let runner = FakeRunner::new([
        ok("{}"),
        ok(&json!({"path":registry}).to_string()),
        ok(COOKED),
        ok(r#"[{"id":"_root"},{"id":"step:build"}]"#),
        ok("[]"),
        ok(r#"{"ids":{"_root":"proj-root","step:build":"proj-child"}}"#),
    ]);
    let receipt = w.run(&runner);
    assert_eq!(receipt.outcome, BeadOutcome::Succeeded, "{receipt:#?}");
    let graph = receipt.graph.expect("graph");
    assert_eq!(
        (
            graph.edges[0].from.to_string().as_str(),
            graph.edges[0].to.to_string().as_str()
        ),
        ("proj-child", "_root")
    );
    assert_eq!(
        (
            graph.edges[1].from.to_string().as_str(),
            graph.edges[1].to.to_string().as_str()
        ),
        ("step:build", "proj-child")
    );
    assert_eq!(
        (
            graph.edges[2].from.to_string().as_str(),
            graph.edges[2].to.to_string().as_str()
        ),
        ("proj-child", "proj-root")
    );
    assert_eq!(runner.calls().len(), 6);
}

#[test]
fn provenance_normalizes_newlines_and_relation_order() {
    let mut w = Workspace::new();
    w.req.relations = serde_json::from_value(json!([
        {"from":"step:build","to":"bead:proj-a","type":"related"},
        {"from":"step:build","to":"bead:proj-b","type":"validates"}
    ]))
    .expect("relations");
    let mut provenance = Vec::new();
    for newline in ["\n", "\r\n", "\r"] {
        fs::write(
            &w.req.template,
            format!("formula = \"sample\"{newline}version = 1{newline}"),
        )
        .expect("template");
        w.req.relations.reverse();
        let runner = FakeRunner::new([
            ok(COOKED),
            ok(r#"[{"id":"proj-1"},{"id":"proj-a"},{"id":"proj-b"}]"#),
            ok("{}"),
        ]);
        assert_eq!(w.run(&runner).outcome, BeadOutcome::Succeeded);
        provenance.push(w.plan()["nodes"][0]["metadata"][PROVENANCE_KEY].clone());
    }
    assert_eq!(provenance[0], provenance[1]);
    assert_eq!(provenance[0], provenance[2]);
}

#[test]
fn dependency_read_rejects_unsafe_type_tokens_before_planning() {
    let w = Workspace::new();
    let rows = existing(&w);
    let before = w.plan();
    let runner = FakeRunner::new([
        ok(COOKED),
        ok(&rows),
        ok(r#"[{"id":"proj-1","dependency_type":"parent-child; echo injected"}]"#),
    ]);
    failed(
        &w.run(&runner),
        "BEADS_GRAPH_READ_FAILED",
        BeadStage::PreviewAttach,
    );
    assert_read_only(&runner);
    assert_eq!(w.plan(), before);
}

#[test]
fn missing_relation_retains_typed_reason_with_nonempty_bd_stderr() {
    for operation in [BeadOperation::PreviewAttach, BeadOperation::Attach] {
        let mut workspace = Workspace::new();
        workspace.req.operation = operation;
        workspace.req.relations = serde_json::from_value(json!([
            {"from": "step:build", "to": "bead:proj-2", "type": "related"}
        ]))
        .expect("relation");
        let stderr = "Issue proj-2 not found\n";
        let mut missing_relation = parent();
        missing_relation.stderr = stderr.into();
        let runner = FakeRunner::new([ok(COOKED), missing_relation]);

        let receipt = workspace.run(&runner);
        let stage = if operation == BeadOperation::Attach {
            BeadStage::Attach
        } else {
            BeadStage::PreviewAttach
        };
        refused(&receipt, "BEADS_GRAPH_RELATION_INVALID", stage);
        let failed_stage = receipt.stages.last().expect("failed stage");
        assert_eq!(
            failed_stage.outcome,
            BeadStageOutcome::Failed {
                code: "BEADS_GRAPH_RELATION_INVALID".into()
            }
        );
        assert!(failed_stage.stderr_excerpt.contains(stderr));
        assert_eq!(failed_stage.stdout_excerpt, "[{\"id\":\"proj-1\"}]");
        assert_eq!(failed_stage.exit_status, Some(0));
        assert_eq!(runner.calls().len(), 2);
        assert_read_only(&runner);
    }
}

fn assert_unconfirmed(receipt: &BeadComposeReceipt, stage: BeadStage) {
    failed(receipt, "BEADS_GRAPH_APPLY_UNCONFIRMED", stage);
    let evidence = &receipt.stages.last().expect("stage").stderr_excerpt;
    assert!(!evidence.contains("nothing was written"), "{evidence}");
}

#[test]
fn attach_apply_exit_zero_with_unusable_response_is_unconfirmed() {
    for response in [
        "not-json",
        "{}",
        r#"{"ids":{"wrong":"proj-9"}}"#,
        r#"{"ids":{"step:build":"proj-9"}}"#,
    ] {
        let mut w = Workspace::new();
        w.req.operation = BeadOperation::Attach;
        let runner = FakeRunner::new([ok(COOKED), parent(), ok(response)]);

        let receipt = w.run(&runner);

        assert_unconfirmed(&receipt, BeadStage::Attach);
        assert!(receipt.graph.is_none(), "{response}: {receipt:#?}");
    }
}

#[test]
fn pour_apply_exit_zero_with_unusable_response_is_unconfirmed() {
    for response in ["not-json", r#"{"ids":{}}"#] {
        let mut w = Workspace::new();
        w.req.operation = BeadOperation::Pour;
        w.req.parent = None;
        w.req.ref_ = None;
        let registry = w.root.join(".beads");
        fs::create_dir(&registry).expect("registry");
        let runner = FakeRunner::new([
            ok(COOKED),
            ok(&json!({ "path": registry }).to_string()),
            ok(COOKED),
            ok(response),
        ]);

        let receipt = w.run(&runner);

        assert_unconfirmed(&receipt, BeadStage::Pour);
    }
}
