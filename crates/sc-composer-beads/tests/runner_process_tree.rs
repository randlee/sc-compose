//! Process-tree containment regression coverage.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use sc_composer_beads::runner::PROCESS_OUTPUT_LIMIT_BYTES;
use sc_composer_beads::{CommandSpec, ProcessRunner, StdProcessRunner};

#[path = "fixtures/runner_orphan_fixture.rs"]
mod fixture;
static NEXT_TEMPORARY_DIRECTORY: AtomicU64 = AtomicU64::new(0);

#[test]
fn normal_nonzero_exit_status_is_preserved() {
    let root = temporary_directory();
    let spec = CommandSpec {
        executable: std::env::current_exe().expect("test executable"),
        args: fixture_args(vec!["exit".into(), "9".into()]),
        working_directory: root.clone(),
    };

    let output = StdProcessRunner
        .run(&spec)
        .expect("run nonzero-exit fixture");

    assert_eq!(output.exit_status, Some(9));
    fs::remove_dir_all(root).expect("cleanup fixture directory");
}

#[cfg(unix)]
#[test]
fn unix_process_group_terminates_a_pipe_holding_descendant() {
    assert_contained_descendant_is_terminated();
}

#[cfg(windows)]
#[test]
fn windows_job_object_terminates_a_pipe_holding_descendant() {
    assert_contained_descendant_is_terminated();
}

#[test]
fn process_fixture_entry() {
    let arguments: Vec<_> = std::env::args().collect();
    if arguments.iter().any(|argument| argument == "--") {
        fixture::run().expect("run process fixture");
    }
}

fn assert_contained_descendant_is_terminated() {
    let root = temporary_directory();
    let state_file = root.join("descendant-state");
    let spec = CommandSpec {
        executable: std::env::current_exe().expect("test executable"),
        args: fixture_args(vec![
            "root".into(),
            (PROCESS_OUTPUT_LIMIT_BYTES + 1).to_string(),
            state_file.to_string_lossy().into_owned(),
        ]),
        working_directory: root.clone(),
    };

    let error = StdProcessRunner
        .run(&spec)
        .expect_err("output cap must terminate the process tree");

    assert!(
        error.to_string().contains("process output limit exceeded"),
        "expected output-limit failure, got: {error}"
    );
    assert_eq!(
        fs::read_to_string(&state_file).expect("descendant started before overflow"),
        "started"
    );
    fs::remove_dir_all(root).expect("cleanup fixture directory");
}

fn fixture_args(arguments: Vec<String>) -> Vec<String> {
    [
        "--exact".to_owned(),
        "process_fixture_entry".to_owned(),
        "--nocapture".to_owned(),
        "--".to_owned(),
    ]
    .into_iter()
    .chain(arguments)
    .collect()
}

fn temporary_directory() -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let sequence = NEXT_TEMPORARY_DIRECTORY.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sc-composer-beads-runner-process-tree-{}-{unique}-{sequence}",
        std::process::id(),
    ));
    fs::create_dir_all(&root).expect("create fixture directory");
    root
}
