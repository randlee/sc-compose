#![cfg(test)]
//! Controlled publication order with unchanged concurrent-attach payload oracles.
use super::{BEFORE_PUBLISH, PUBLICATION, with_publication};
use crate::paths::public_path_display as public_path;
use crate::*;
use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

fn ok(stdout: &str) -> ProcessOutput {
    ProcessOutput {
        exit_status: Some(0),
        stdout: stdout.into(),
        stderr: String::new(),
        elapsed: Duration::ZERO,
    }
}
fn parent() -> ProcessOutput {
    ok(r#"[{"id":"proj-1"}]"#)
}

struct Workspace {
    _directory: tempfile::TempDir,
    root: PathBuf,
    req: BeadComposeRequest,
}
impl Workspace {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(directory.path()).unwrap();
        let mut req = crate::execute::tests::request(&root, BeadOperation::Attach);
        req.compose_variables.clear();
        req.bead_variables.clear();
        req.formula_name = Some(FormulaName::new("sample").unwrap());
        req.parent = Some(BeadId::new("proj-1").unwrap());
        req.pour_authorization = Some(PourAuthorization::CreatePersistentBeads);
        Self {
            _directory: directory,
            root,
            req,
        }
    }
}

type Calls = Arc<Mutex<Vec<Vec<String>>>>;

fn install_hook(
    ready: mpsc::Sender<()>,
    permit: mpsc::Receiver<()>,
    worker: &'static str,
    calls: Calls,
) {
    let mut publication = 0;
    BEFORE_PUBLISH.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || {
            publication += 1;
            let kind = if publication == 1 {
                "formula"
            } else {
                "graph plan"
            };
            let stage = format!("{worker} {kind} publication #{publication}");
            ready.send(()).unwrap_or_else(|error| {
                panic!("controller disconnected: stage={stage}, calls={calls:?}; {error}")
            });
            receive(&permit, &stage, &calls);
        }));
    });
}

fn receive(receiver: &mpsc::Receiver<()>, stage: &str, calls: &impl std::fmt::Debug) {
    // A failure-only hang backstop; ordering is driven by channel permits.
    receiver
        .recv_timeout(Duration::from_secs(600))
        .unwrap_or_else(|error| {
            panic!("publication hang backstop: stage={stage}, calls={calls:?}; {error}")
        });
}

fn run_in_publish_order(
    requests: &[BeadComposeRequest],
    runners: &[ConcurrentRunner],
) -> [BeadComposeReceipt; 2] {
    let (ready_a, reached_a) = mpsc::channel();
    let (ready_b, reached_b) = mpsc::channel();
    let (allow_a, permit_a) = mpsc::channel();
    let (allow_b, permit_b) = mpsc::channel();
    std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            install_hook(ready_a, permit_a, "alpha", Arc::clone(&runners[0].calls));
            execute(
                &requests[0],
                crate::BeadExecution {
                    runner: Some(&runners[0]),
                    ..crate::BeadExecution::default()
                },
            )
            .expect("first request")
        });
        let b = scope.spawn(|| {
            install_hook(ready_b, permit_b, "beta", Arc::clone(&runners[1].calls));
            execute(
                &requests[1],
                crate::BeadExecution {
                    runner: Some(&runners[1]),
                    ..crate::BeadExecution::default()
                },
            )
            .expect("second request")
        });
        receive(
            &reached_a,
            "controller waiting for alpha formula",
            &runners[0].calls,
        );
        receive(
            &reached_b,
            "controller waiting for beta formula",
            &runners[1].calls,
        );
        allow_a.send(()).unwrap(); // alpha formula
        receive(
            &reached_a,
            "controller waiting for alpha graph plan",
            &runners[0].calls,
        ); // alpha has consumed its formula and reached its plan
        allow_b.send(()).unwrap(); // beta formula
        receive(
            &reached_b,
            "controller waiting for beta graph plan",
            &runners[1].calls,
        );
        allow_a.send(()).unwrap(); // alpha plan
        let first = a.join().expect("first thread");
        allow_b.send(()).unwrap(); // beta plan
        [first, b.join().expect("second thread")]
    })
}

#[derive(Default)]
struct ConcurrentRunner {
    calls: Calls,
    formula: Mutex<Option<Value>>,
    plan: Mutex<Option<Value>>,
}

impl ProcessRunner for ConcurrentRunner {
    fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
        self.calls
            .lock()
            .expect("call transcript")
            .push(spec.argv());
        match spec.args[0].as_str() {
            "cook" => {
                let path = std::path::Path::new(&spec.args[1]);
                assert!(
                    path.to_string_lossy().ends_with(".formula.toml")
                        || path.to_string_lossy().ends_with(".formula.json"),
                    "bd must recognize the formula format"
                );
                let text = fs::read_to_string(path).expect("own formula input");
                let formula: Value = if path.extension().is_some_and(|ext| ext == "json") {
                    serde_json::from_str(&text).expect("JSON formula")
                } else {
                    serde_json::to_value(
                        toml::from_str::<toml::Value>(&text).expect("TOML formula"),
                    )
                    .expect("formula JSON")
                };
                *self.formula.lock().expect("formula") = Some(formula.clone());
                Ok(ok(&formula.to_string()))
            }
            "show" => Ok(parent()),
            "create" => {
                let plan: Value =
                    serde_json::from_slice(&fs::read(&spec.args[2]).expect("own graph input"))
                        .expect("graph JSON");
                let ids: serde_json::Map<String, Value> = plan["nodes"]
                    .as_array()
                    .expect("nodes")
                    .iter()
                    .map(|node| {
                        (
                            node["key"].as_str().expect("key").into(),
                            node["id"].clone(),
                        )
                    })
                    .collect();
                *self.plan.lock().expect("plan") = Some(plan);
                Ok(ok(&json!({"ids":ids}).to_string()))
            }
            other => panic!("unexpected bd command: {other}"),
        }
    }
}

#[test]
fn concurrent_attaches_keep_complete_inputs_and_receipts_in_controlled_publish_order() {
    for suffix in ["toml", "json"] {
        let mut w = Workspace::new();
        w.req.operation = BeadOperation::Attach;
        w.req.template = w.root.join(format!("sample.formula.{suffix}.j2"));
        w.req.rendered_formula = w.root.join(format!("sample.formula.{suffix}"));
        fs::write(&w.req.template, if suffix == "toml" {
            "formula = \"sample\"\ntype = \"workflow\"\n[[steps]]\nid = \"{{{ step }}}\"\ntitle = \"{{{ title }}}\"\ndescription = \"{{{ description }}}\"\n"
        } else {
            r#"{"formula":"sample","type":"workflow","steps":[{"id":"{{{ step }}}","title":"{{{ title }}}","description":"{{{ description }}}"}]}"#
        }).expect("template");
        let runners = [ConcurrentRunner::default(), ConcurrentRunner::default()];
        let requests: Vec<_> = ["alpha", "beta"]
            .into_iter()
            .map(|step| {
                let mut request = w.req.clone();
                request.ref_ = Some(GraphRef::new(step).expect("ref"));
                request.compose_variables = serde_json::Map::from_iter([
                    ("step".into(), json!(step)),
                    ("title".into(), json!(format!("{step} – own title"))),
                    (
                        "description".into(),
                        json!(format!("{step} {}", step.repeat(100))),
                    ),
                ]);
                request
            })
            .collect();
        let receipts = run_in_publish_order(&requests, &runners);
        for ((request, runner), receipt) in requests.iter().zip(&runners).zip(&receipts) {
            assert_receipt(&w, suffix, request, runner, receipt);
        }
        assert_published(&w, suffix, &runners);
    }
}

fn assert_receipt(
    w: &Workspace,
    suffix: &str,
    request: &BeadComposeRequest,
    runner: &ConcurrentRunner,
    receipt: &BeadComposeReceipt,
) {
    assert_eq!(receipt.outcome, BeadOutcome::Succeeded, "{receipt:#?}");
    let step = request.compose_variables["step"].as_str().expect("step");
    let expected_formula = json!({"formula":"sample","type":"workflow","steps":[{
        "id":step,"title":request.compose_variables["title"],"description":request.compose_variables["description"]
    }]});
    assert_eq!(
        runner
            .formula
            .lock()
            .expect("formula")
            .as_ref()
            .expect("consumed formula"),
        &expected_formula
    );
    let plan = runner.plan.lock().expect("plan");
    let plan = plan.as_ref().expect("consumed plan");
    let graph = receipt.graph.as_ref().expect("graph");
    let id = format!("proj-1.{step}-{step}");
    assert_eq!(graph.ids[&StepId::new(step).expect("step")].as_str(), id);
    assert_eq!(graph.ref_.as_ref().expect("ref").as_str(), step);
    assert_eq!(graph.nodes[0].action, BeadNodeAction::Created);
    assert_eq!(graph.nodes[0].id.as_ref().expect("node id").as_str(), id);
    let provenance = &plan["nodes"][0]["metadata"][PROVENANCE_KEY];
    assert_eq!(provenance["ref"], step);
    assert_eq!(provenance["step"], step);
    assert_eq!(provenance["revision"], json!(graph.revision));
    assert_eq!(
        plan,
        &json!({"edges":[],"nodes":[{
            "key":step,"id":id,"parent_id":"proj-1", "title":request.compose_variables["title"],
            "description":request.compose_variables["description"],"metadata":{PROVENANCE_KEY:provenance}
        }]})
    );
    assert_eq!(
        receipt.rendered_formula,
        PathBuf::from(public_path(&w.req.rendered_formula))
    );
    assert_eq!(
        graph.plan_path.as_ref().expect("public plan"),
        &PathBuf::from(public_path(
            &w.req
                .rendered_formula
                .with_extension(format!("{suffix}.graph.json")),
        ))
    );
}

fn assert_published(w: &Workspace, suffix: &str, runners: &[ConcurrentRunner]) {
    let public_formula = fs::read_to_string(&w.req.rendered_formula).expect("published formula");
    let public_formula: Value = if suffix == "json" {
        serde_json::from_str(&public_formula).unwrap()
    } else {
        serde_json::to_value(toml::from_str::<toml::Value>(&public_formula).unwrap()).unwrap()
    };
    assert!(
        runners
            .iter()
            .any(|runner| runner.formula.lock().unwrap().as_ref() == Some(&public_formula)),
        "public formula must be one complete request"
    );
    assert_eq!(
        runners[1].formula.lock().unwrap().as_ref(),
        Some(&public_formula)
    );
    let public_plan: Value = serde_json::from_slice(
        &fs::read(
            w.req
                .rendered_formula
                .with_extension(format!("{suffix}.graph.json")),
        )
        .expect("published plan"),
    )
    .expect("plan JSON");
    assert!(
        runners
            .iter()
            .any(|runner| runner.plan.lock().unwrap().as_ref() == Some(&public_plan)),
        "public plan must be one complete request"
    );
    assert_eq!(runners[1].plan.lock().unwrap().as_ref(), Some(&public_plan));
    assert!(
        !fs::read_dir(&w.root).unwrap().any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".sc-compose")),
        "private inputs must be cleaned up"
    );
}

#[test]
fn publications_wait_for_the_held_critical_section_without_timed_retries() {
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("published");
    let (entered, first_entered) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let (started, second_started) = mpsc::channel();
    let order = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        let destination = &destination;
        let order = &order;
        let first = scope.spawn(move || {
            with_publication(|| {
                entered.send(()).unwrap();
                receive(&released, "first publication waiting for release", order);
                order.lock().unwrap().push("first");
                fs::write(destination, b"first").unwrap();
                Ok(())
            })
            .unwrap();
        });
        receive(
            &first_entered,
            "controller waiting for first publication",
            order,
        );
        let second = scope.spawn(move || {
            started.send(()).unwrap();
            with_publication(|| {
                order.lock().unwrap().push("second");
                fs::write(destination, b"second").unwrap();
                Ok(())
            })
            .unwrap();
        });
        receive(
            &second_started,
            "controller waiting for second publication",
            order,
        );
        assert!(matches!(
            PUBLICATION.try_lock(),
            Err(std::sync::TryLockError::WouldBlock)
        ));
        release.send(()).unwrap();
        first.join().unwrap();
        second.join().unwrap();
    });
    assert_eq!(*order.lock().unwrap(), ["first", "second"]);
    assert_eq!(fs::read(destination).unwrap(), b"second");
}
