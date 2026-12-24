//! FR-24.2: schema-less render output stays byte-identical to sc-compose v1.7.0.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

#[path = "support/mod.rs"]
mod support;

use support::{ScComposeCommand, repo_root, temp_root};

#[derive(serde::Deserialize)]
struct Manifest {
    v170: V170,
    cases: Vec<Case>,
}

#[derive(serde::Deserialize)]
struct V170 {
    version: String,
    commit: String,
    binary_sha256: String,
}

#[derive(serde::Deserialize)]
struct Case {
    id: String,
    origin: String,
    exit: i32,
    code: Option<String>,
}

#[derive(serde::Deserialize)]
struct ApprovedExceptions {
    exceptions: Vec<serde_json::Value>,
}

const V170_COMMIT: &str = "f4fda4b9da1d515286152b86208917d6d2125407";

fn v170_dir() -> PathBuf {
    repo_root().join("tests/fixtures/render-regressions/v170")
}

fn expected_output(golden: &std::path::Path, template: &std::path::Path) -> Vec<u8> {
    let mut expected = fs::read(golden).unwrap();
    let source = fs::read(template).unwrap();
    if !expected.is_empty() {
        if source.ends_with(b"\r\n") {
            expected.extend_from_slice(b"\r\n");
        } else if source.ends_with(b"\n") {
            expected.push(b'\n');
        }
    }
    expected
}

fn load_manifest() -> Manifest {
    serde_json::from_slice(&fs::read(v170_dir().join("manifest.json")).unwrap()).unwrap()
}

fn load_approved_exceptions() -> ApprovedExceptions {
    let path = repo_root().join("tests/fixtures/render-regressions/approved-exceptions.json");
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn expected_diagnostic_code(
    case: &Case,
    exceptions: &ApprovedExceptions,
) -> Result<String, String> {
    let matches: Vec<_> = exceptions
        .exceptions
        .iter()
        .filter(|entry| entry["case_id"].as_str() == Some(case.id.as_str()))
        .collect();
    match matches.as_slice() {
        [] => case
            .code
            .clone()
            .ok_or_else(|| format!("{} has no manifest diagnostic code", case.id)),
        [entry] => {
            let approved = entry["approved_value"]
                .as_str()
                .ok_or_else(|| format!("{} exception has no approved code", case.id))?;
            if entry["id"].as_str() != Some(case.id.as_str())
                || entry["origin"].as_str() != Some(case.origin.as_str())
                || entry["field"].as_str() != Some("code")
                || entry["v1.7.0_value"].as_str() != case.code.as_deref()
                || entry["requirement"].as_str() != Some("FR-24.2")
                || entry["approval"]["kind"].as_str() != Some("explicit-user")
            {
                return Err(format!(
                    "{} exception does not match its approved case",
                    case.id
                ));
            }
            Ok(approved.to_owned())
        }
        _ => Err(format!("{} has duplicate approved exceptions", case.id)),
    }
}

fn diagnostic_code_matches(case: &Case, actual: &str, exceptions: &ApprovedExceptions) -> bool {
    expected_diagnostic_code(case, exceptions).is_ok_and(|expected| actual == expected)
}

fn run_case(
    root: &std::path::Path,
    case: &Case,
    json: bool,
    output: Option<&std::path::Path>,
) -> std::process::Output {
    let template = format!("{}.j2", case.id);
    let vars = format!("{}.vars.json", case.id);
    let mut command = ScComposeCommand::render_file(root, &template);
    if root.join(&vars).is_file() {
        command.arg("--var-file").arg(root.join(vars));
    }
    if let Some(path) = output {
        command.arg("--output").arg(path);
    }
    if json {
        command.arg("--json");
    }
    command.run()
}

#[test]
fn golden_manifest_names_the_v170_binary() {
    let manifest = load_manifest();
    assert_eq!(manifest.v170.version, "sc-compose 1.7.0");
    assert_eq!(manifest.v170.commit, V170_COMMIT);
    assert_eq!(manifest.v170.binary_sha256.len(), 64);
    assert!(
        manifest
            .v170
            .binary_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    );
}

#[test]
fn golden_manifest_matches_the_corpus_directory() {
    let root = v170_dir();
    let corpus = root.join("corpus");
    let golden = root.join("golden");
    let mut corpus_ids: Vec<String> = fs::read_dir(&corpus)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "j2"))
        .map(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .trim_end_matches(".j2")
                .to_owned()
        })
        .collect();
    let manifest = load_manifest();
    let mut case_ids: Vec<String> = manifest.cases.iter().map(|case| case.id.clone()).collect();
    corpus_ids.sort();
    case_ids.sort();

    assert_eq!(corpus_ids, case_ids);
    assert!(
        manifest.cases.len() >= 49,
        "expected at least the 49 manifest-SHA templates"
    );

    let mut seen = HashSet::new();
    for case in &manifest.cases {
        assert!(seen.insert(&case.id), "duplicate case id: {}", case.id);
        assert!(!case.origin.is_empty(), "missing origin for {}", case.id);
        let stdout = golden.join(format!("{}.stdout", case.id));
        let output = golden.join(format!("{}.out", case.id));
        if case.exit == 0 {
            assert!(stdout.is_file(), "missing stdout golden for {}", case.id);
            assert!(output.is_file(), "missing output golden for {}", case.id);
            assert!(
                case.code.is_none(),
                "success case {} has an error code",
                case.id
            );
        } else {
            assert!(
                !stdout.exists(),
                "unexpected stdout golden for failing case {}",
                case.id
            );
            assert!(
                !output.exists(),
                "unexpected output golden for failing case {}",
                case.id
            );
            assert!(
                case.code.is_some(),
                "missing diagnostic code for {}",
                case.id
            );
        }
    }
}

#[test]
fn approved_exceptions_name_unique_manifest_cases() {
    let manifest = load_manifest();
    let exceptions = load_approved_exceptions();
    let case_ids: HashSet<_> = manifest.cases.iter().map(|case| case.id.as_str()).collect();
    let mut exception_ids = HashSet::new();
    for entry in &exceptions.exceptions {
        if let Some(case_id) = entry["case_id"].as_str() {
            assert!(
                case_ids.contains(case_id),
                "exception names unknown case {case_id}"
            );
            assert!(
                exception_ids.insert(case_id),
                "duplicate exception for {case_id}"
            );
        }
    }
}

#[test]
fn approved_codes_do_not_exempt_unlisted_or_stale_differences() {
    let exceptions = load_approved_exceptions();
    let approved_case = Case {
        id: "sc-compose-beads-json-workflow.formula.json".to_owned(),
        origin:
            "sc-compose:crates/sc-composer-beads/tests/fixtures/beads/json-workflow.formula.json.j2"
                .to_owned(),
        exit: 2,
        code: Some("ERR_RENDER_WRITE".to_owned()),
    };
    assert!(diagnostic_code_matches(
        &approved_case,
        "ERR_RENDER_TEMPLATE",
        &exceptions
    ));
    assert!(!diagnostic_code_matches(
        &approved_case,
        "ERR_RENDER_WRITE",
        &exceptions
    ));

    let unlisted_case = Case {
        id: "unlisted-case".to_owned(),
        origin: "unlisted/template.j2".to_owned(),
        exit: 2,
        code: Some("ERR_RENDER_WRITE".to_owned()),
    };
    assert!(!diagnostic_code_matches(
        &unlisted_case,
        "ERR_RENDER_TEMPLATE",
        &exceptions
    ));
}

#[test]
fn candidate_matches_every_v170_golden() {
    let fixture_root = v170_dir();
    let corpus = fixture_root.join("corpus");
    let golden = fixture_root.join("golden");
    let manifest = load_manifest();
    let exceptions = load_approved_exceptions();
    let mut failures = Vec::new();

    for case in &manifest.cases {
        let root = temp_root("v170-golden");
        let template = format!("{}.j2", case.id);
        fs::copy(corpus.join(&template), root.join(&template)).unwrap();
        let vars = format!("{}.vars.json", case.id);
        let vars_source = corpus.join(&vars);
        if vars_source.is_file() {
            fs::copy(vars_source, root.join(&vars)).unwrap();
        }

        let rendered = run_case(&root, case, false, None);
        if rendered.status.code() != Some(case.exit) {
            failures.push(format!(
                "{} ({}): exit {:?} != {}",
                case.id,
                case.origin,
                rendered.status.code(),
                case.exit
            ));
        }
        if case.exit == 0 {
            let expected_stdout = fs::read(golden.join(format!("{}.stdout", case.id))).unwrap();
            if rendered.stdout != expected_stdout {
                failures.push(format!("{} ({}): stdout differs", case.id, case.origin));
            }
            let output_path = root.join("out.txt");
            let written = run_case(&root, case, false, Some(&output_path));
            if written.status.code() != Some(0) {
                failures.push(format!(
                    "{} ({}): --output exit {:?} != 0",
                    case.id,
                    case.origin,
                    written.status.code()
                ));
            }
            if !written.stdout.is_empty() {
                failures.push(format!(
                    "{} ({}): --output wrote to stdout",
                    case.id, case.origin
                ));
            }
            match fs::read(&output_path) {
                Ok(actual) => {
                    let expected = expected_output(
                        &golden.join(format!("{}.out", case.id)),
                        &corpus.join(&template),
                    );
                    if actual != expected {
                        failures.push(format!(
                            "{} ({}): --output bytes differ",
                            case.id, case.origin
                        ));
                    }
                }
                Err(error) => failures.push(format!(
                    "{} ({}): --output file missing: {error}",
                    case.id, case.origin
                )),
            }
        } else {
            let json = run_case(&root, case, true, None);
            if json.status.code() != Some(case.exit) {
                failures.push(format!(
                    "{} ({}): --json exit {:?} != {}",
                    case.id,
                    case.origin,
                    json.status.code(),
                    case.exit
                ));
            }
            match serde_json::from_slice::<serde_json::Value>(&json.stdout) {
                Ok(value)
                    if value["diagnostics"][0]["code"]
                        .as_str()
                        .is_some_and(|actual| {
                            expected_diagnostic_code(case, &exceptions)
                                .is_ok_and(|expected| actual == expected)
                        }) => {}
                Ok(value) => failures.push(format!(
                    "{} ({}): diagnostic code {:?} != {:?}",
                    case.id,
                    case.origin,
                    value["diagnostics"][0]["code"],
                    expected_diagnostic_code(case, &exceptions)
                )),
                Err(error) => failures.push(format!(
                    "{} ({}): invalid --json output: {error}",
                    case.id, case.origin
                )),
            }
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
