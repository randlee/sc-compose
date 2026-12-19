//! CLI error values captured once from 09672ed4, before the ADR-0029 conversion.
//!
//! `{root}` is substituted literally in argv, file contents and symlink targets.
//! Its forward-slash spelling also works inside JSON request files on Windows.
//! Every JSON `message` is blanked. OS I/O cause strings for config-read and
//! output-write failures are required to be nonempty and represented by
//! `<IO_CAUSE>`; their wording is platform-specific, not the error contract.
//! Coverage also names existing deterministic tests needing fake bd or an
//! environment override. The two graph tests below fill the uncovered codes.

#[path = "support/mod.rs"]
mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};
use support::{sc_compose, temp_root, write_file};

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    code: String,
    unix_only: bool,
    files: BTreeMap<String, String>,
    argv: Vec<String>,
    #[serde(default)]
    symlinks: BTreeMap<String, String>,
    #[serde(default)]
    generate: Option<Generate>,
    expect_exit: Option<i32>,
}

#[derive(Deserialize)]
struct Generate {
    chain: Chain,
}

#[derive(Deserialize)]
struct Chain {
    prefix: String,
    count: usize,
    start: String,
}

#[derive(Deserialize)]
struct Fixture {
    schema: String,
    base: String,
    cases: Vec<Snapshot>,
}

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    code: String,
    exit: i32,
    table_exit: i32,
    expect_exit: Option<i32>,
    unix_only: bool,
    argv: Vec<String>,
    json: Value,
}

fn without_verbatim_prefix(text: &str) -> String {
    text.replace("\\\\?\\UNC\\", "\\\\").replace("\\\\?\\", "")
}

fn normalise(text: &str, roots: &[String]) -> String {
    let mut result = without_verbatim_prefix(text);
    for root in roots {
        let root = without_verbatim_prefix(root).replace('\\', "/");
        assert!(!root.is_empty());
        // Slash mapping preserves byte offsets, including in UTF-8 strings.
        let comparable = result.replace('\\', "/");
        let matches: Vec<_> = comparable.match_indices(&root).map(|(at, _)| at).collect();
        for at in matches.into_iter().rev() {
            result.replace_range(at..at + root.len(), "<ROOT>");
        }
    }
    if result.contains("<ROOT>") {
        result = result.replace('\\', "/");
    }
    result
}

fn normalise_json(value: &mut Value, roots: &[String], io_cause: bool) {
    match value {
        Value::String(text) => *text = normalise(text, roots),
        Value::Array(values) => {
            for item in values {
                normalise_json(item, roots, io_cause);
            }
        }
        Value::Object(values) => {
            for (key, item) in values {
                if key == "message" {
                    *item = Value::String(String::new());
                } else if key == "cause" && io_cause && !item.is_null() {
                    tokenise_io_cause(item);
                } else {
                    normalise_json(item, roots, io_cause);
                }
            }
        }
        _ => {}
    }
}

fn tokenise_io_cause(value: &mut Value) {
    match value {
        Value::String(text) => {
            assert!(!text.is_empty(), "I/O cause must remain nonempty");
            *text = "<IO_CAUSE>".into();
        }
        Value::Array(values) => {
            assert!(!values.is_empty(), "I/O cause must remain present");
            for item in values {
                tokenise_io_cause(item);
            }
        }
        _ => panic!("unexpected I/O cause shape: {value}"),
    }
}

fn prepare(case: &Case, root: &Path, spelling: &str) {
    for (name, contents) in &case.files {
        write_file(&root.join(name), &contents.replace("{root}", spelling));
    }
    if let Some(generate) = &case.generate {
        let chain = &generate.chain;
        assert!(chain.count > 0);
        for index in 1..=chain.count {
            let contents = if index == chain.count {
                "done".to_owned()
            } else {
                format!("@<{}{:04}.md>\n", chain.prefix, index + 1)
            };
            write_file(
                &root.join(format!("{}{:04}.md", chain.prefix, index)),
                &contents,
            );
        }
        write_file(
            &root.join(&chain.start),
            &format!("@<{}0001.md>\n", chain.prefix),
        );
    }
    for (name, target) in &case.symlinks {
        let link = root.join(name);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        create_symlink(&target.replace("{root}", spelling), &link);
    }
}

#[cfg(unix)]
fn create_symlink(target: &str, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(not(unix))]
fn create_symlink(_target: &str, _link: &Path) {
    panic!("symlink cases must be marked unix_only");
}

fn contains_wire(value: &Value, code: &str) -> bool {
    match value {
        Value::String(text) => text == code,
        Value::Array(values) => values.iter().any(|item| contains_wire(item, code)),
        Value::Object(values) => values.values().any(|item| contains_wire(item, code)),
        _ => false,
    }
}

#[test]
fn every_case_matches_the_captured_contract() {
    let windows_roots = vec![r"C:\root".to_owned()];
    assert_eq!(
        normalise(r"\\?\C:\root\leaf", &windows_roots),
        "<ROOT>/leaf"
    );
    assert_eq!(normalise(r"literal\text", &windows_roots), r"literal\text");
    let unc_roots = vec![r"\\server\share\root".to_owned()];
    assert_eq!(
        normalise(r"\\?\UNC\server\share\root\leaf", &unc_roots),
        "<ROOT>/leaf"
    );
    let cases: Cases =
        serde_json::from_str(include_str!("fixtures/error_contract_cases.json")).unwrap();
    let fixture: Fixture =
        serde_json::from_str(include_str!("fixtures/error_contract_v190.json")).unwrap();
    assert_eq!(fixture.schema, "sc-compose/error-contract/1");
    assert_eq!(fixture.base, "09672ed4c2f77681e722cad3725559454b4380fd");
    assert_eq!(cases.cases.len(), fixture.cases.len());
    let observed_exits: BTreeMap<_, _> = cases
        .cases
        .iter()
        .filter_map(|case| case.expect_exit.map(|exit| (case.id.as_str(), exit)))
        .collect();
    assert_eq!(
        observed_exits,
        BTreeMap::from([
            ("include_filesystem_loop", 3),
            ("beads_graph_id_invalid_request_parse", 3),
            ("val_object_shape", 3),
            ("val_missing_frontmatter", 0),
            ("val_undeclared_token", 0),
        ])
    );
    for (case, snapshot) in cases.cases.iter().zip(&fixture.cases) {
        assert_eq!(case.id, snapshot.id);
        assert_eq!(case.code, snapshot.code, "{}", case.id);
        assert_eq!(case.argv, snapshot.argv, "{}", case.id);
        assert_eq!(case.unix_only, snapshot.unix_only, "{}", case.id);
        assert_eq!(case.expect_exit, snapshot.expect_exit, "{}", case.id);
        assert_eq!(
            snapshot.exit,
            snapshot.expect_exit.unwrap_or(snapshot.table_exit),
            "{}",
            case.id
        );
        if case.unix_only && !cfg!(unix) {
            continue;
        }
        let root = temp_root(&format!("error-contract-{}", case.id));
        let spelling = root.to_str().unwrap().replace('\\', "/");
        let roots = vec![
            root.to_str().unwrap().to_owned(),
            root.canonicalize().unwrap().to_str().unwrap().to_owned(),
        ];
        prepare(case, &root, &spelling);
        let output = sc_compose()
            .current_dir(&root)
            .args(case.argv.iter().map(|arg| arg.replace("{root}", &spelling)))
            .run();
        assert_eq!(
            output.status.code(),
            Some(snapshot.exit),
            "{}: {output:?}",
            case.id
        );
        let mut actual: Value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|error| panic!("{}: {error}: {output:?}", case.id));
        assert!(
            contains_wire(&actual, &case.code),
            "{}: missing {}: {actual}",
            case.id,
            case.code
        );
        normalise_json(
            &mut actual,
            &roots,
            matches!(case.code.as_str(), "ERR_CONFIG_READ" | "ERR_RENDER_WRITE"),
        );
        assert_eq!(actual, snapshot.json, "{}", case.id);
    }
}

#[cfg(unix)]
fn fake_bd(root: &Path) -> PathBuf {
    let executable = root.join("fake-bd");
    support::fake_exec::install(
        &executable,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> bd.trace\ncase \"$1\" in\n cook) cat cooked.json ;;\n create) if [ \"$4\" = --dry-run ]; then printf '{}'; else exit 93; fi ;;\n show) cat rows.json ;;\n dep) if [ \"$2\" = list ]; then printf '[]'; else exit 91; fi ;;\n *) exit 92 ;;\nesac\n",
    );
    executable
}

#[cfg(windows)]
fn fake_bd(root: &Path) -> PathBuf {
    let executable = root.join("fake-bd.cmd");
    write_file(
        &executable,
        "@echo off\r\necho %*>>bd.trace\r\nif /I \"%~1\"==\"cook\" (type cooked.json & exit /b 0)\r\nif /I \"%~1\"==\"create\" if /I \"%~4\"==\"--dry-run\" (echo {} & exit /b 0)\r\nif /I \"%~1\"==\"show\" (type rows.json & exit /b 0)\r\nif /I \"%~1\"==\"dep\" if /I \"%~2\"==\"list\" (echo [] & exit /b 0)\r\nexit /b 92\r\n",
    );
    executable
}

fn graph_refusal(missing_edge: bool) -> (Value, String) {
    let root = temp_root("error-contract-graph");
    let bd = fake_bd(&root);
    write_file(&root.join("m.formula.toml.j2"), "formula = \"m\"\n");
    write_file(
        &root.join("cooked.json"),
        r#"{"formula":"m","type":"workflow","steps":[{"id":"a","title":"A"}]}"#,
    );
    let rows = if missing_edge {
        json!([{"id":"proj-1"}])
    } else {
        json!([])
    };
    write_file(&root.join("rows.json"), &rows.to_string());
    let request = json!({"schema":"sc-compose/beads/v1", "operation":"preview_attach",
        "working_directory":root.to_path_buf(), "template":"m.formula.toml.j2",
        "rendered_formula":root.join("out.formula.toml"), "compose_variables":{},
        "bead_variables":{}, "parent":"proj-1", "ref":"r", "bd_executable":bd,
        "relations":[]});
    write_file(&root.join("request.json"), &request.to_string());
    let run = || {
        sc_compose()
            .current_dir(&root)
            .args(["bead", "preview-attach", "--render-by", "bd", "--request"])
            .arg(root.join("request.json"))
            .arg("--json")
            .run()
    };
    if missing_edge {
        // Obtain the existing node's provenance through the real CLI preview,
        // as existing_bd_owned does in the library's graph tests.
        let preview = run();
        assert!(preview.status.success(), "{preview:?}");
        let plan: Value = serde_json::from_slice(
            &std::fs::read(root.join("out.formula.toml.graph.json")).unwrap(),
        )
        .unwrap();
        let metadata = &plan["nodes"][0]["metadata"];
        assert!(metadata.is_object(), "{plan}");
        write_file(
            &root.join("rows.json"),
            &json!([
                {"id":"proj-1"}, {"id":"proj-1.r-a","metadata":metadata}
            ])
            .to_string(),
        );
    }
    let output = run();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = serde_json::from_slice(&output.stdout).unwrap();
    let trace = std::fs::read_to_string(root.join("bd.trace")).unwrap();
    assert!(
        trace.lines().all(|line| line.starts_with("cook ")
            || line.starts_with("show ")
            || line.starts_with("dep list ")
            || (line.starts_with("create --graph ") && line.ends_with(" --dry-run --json"))),
        "unexpected mutation: {trace}"
    );
    (value, trace)
}

#[test]
fn fake_bd_missing_parent_keeps_the_contract() {
    let (value, trace) = graph_refusal(false);
    assert_eq!(
        value["payload"]["outcome"],
        json!({"refused":{"code":"BEADS_GRAPH_PARENT_NOT_FOUND"}})
    );
    assert!(value["payload"].get("error").is_none());
    let stage = value["payload"]["stages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(stage["stage"], "preview_attach");
    assert_eq!(
        stage["outcome"],
        json!({"failed":{"code":"BEADS_GRAPH_PARENT_NOT_FOUND"}})
    );
    assert_eq!(stage["stdout_excerpt"], "[]");
    assert!(stage["stderr_excerpt"].as_str().unwrap().contains("proj-1"));
    assert!(trace.lines().any(|line| line.starts_with("show ")));
}

#[test]
fn fake_bd_missing_edge_keeps_the_contract() {
    let (value, trace) = graph_refusal(true);
    assert_eq!(
        value["payload"]["outcome"],
        json!({"refused":{"code":"BEADS_GRAPH_EDGE_MISSING"}})
    );
    assert_eq!(
        value["payload"]["missing_edges"],
        json!([{"from":"proj-1.r-a","to":"proj-1","type":"parent-child"}])
    );
    assert!(value["payload"].get("error").is_none());
    let stage = value["payload"]["stages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(stage["stage"], "preview_attach");
    assert_eq!(
        stage["outcome"],
        json!({"failed":{"code":"BEADS_GRAPH_EDGE_MISSING"}})
    );
    assert!(trace.lines().any(|line| line.starts_with("dep list ")));
}
