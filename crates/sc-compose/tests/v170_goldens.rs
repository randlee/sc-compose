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

const V170_COMMIT: &str = "f4fda4b9da1d515286152b86208917d6d2125407";

fn v170_dir() -> PathBuf {
    repo_root().join("tests/fixtures/render-regressions/v170")
}

fn load_manifest() -> Manifest {
    serde_json::from_slice(&fs::read(v170_dir().join("manifest.json")).unwrap()).unwrap()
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
fn candidate_matches_every_v170_golden() {
    let fixture_root = v170_dir();
    let corpus = fixture_root.join("corpus");
    let golden = fixture_root.join("golden");
    let manifest = load_manifest();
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
                    let expected = fs::read(golden.join(format!("{}.out", case.id))).unwrap();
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
                    if value["diagnostics"][0]["code"] == case.code.as_deref().unwrap_or("") => {}
                Ok(value) => failures.push(format!(
                    "{} ({}): diagnostic code {:?} != {:?}",
                    case.id, case.origin, value["diagnostics"][0]["code"], case.code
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
