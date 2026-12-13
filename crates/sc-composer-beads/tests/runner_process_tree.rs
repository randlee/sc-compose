//! Process-tree containment regression coverage.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sc_composer_beads::runner::PROCESS_OUTPUT_LIMIT_BYTES;
use sc_composer_beads::{CommandSpec, ProcessRunner, StdProcessRunner};

#[path = "fixtures/runner_orphan_fixture.rs"]
mod fixture;
static NEXT_TEMPORARY_DIRECTORY: AtomicU64 = AtomicU64::new(0);
// The passing path is message-driven; these deadlines guard only a regression.
const FAILURE_DEADLINE: Duration = Duration::from_secs(30);
const CLEANUP_DEADLINE: Duration = Duration::from_secs(5);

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

    let (sender, receiver) = mpsc::sync_channel(1);
    let worker = thread::spawn(move || {
        let _ = sender.send(StdProcessRunner.run(&spec));
    });
    let error = match receiver.recv_timeout(FAILURE_DEADLINE) {
        Ok(result) => result
            .expect_err("output cap must terminate the process tree")
            .to_string(),
        Err(RecvTimeoutError::Timeout) => {
            let pids = fs::read_to_string(&state_file).expect("fixture process IDs");
            terminate_fixture_descendant(&pids).expect("terminate test descendant");
            match receiver.recv_timeout(CLEANUP_DEADLINE) {
                Ok(_) => {
                    worker.join().expect("runner worker after fixture cleanup");
                    panic!(
                        "runner did not terminate the process tree before the failure-only deadline"
                    );
                }
                Err(RecvTimeoutError::Timeout) => {
                    panic!("runner remained blocked after test-controlled fixture cleanup");
                }
                Err(RecvTimeoutError::Disconnected) => {
                    panic!("runner worker disconnected after fixture cleanup");
                }
            }
        }
        Err(RecvTimeoutError::Disconnected) => panic!("runner worker disconnected"),
    };

    assert!(
        error.contains("process output limit exceeded"),
        "expected output-limit failure, got: {error}"
    );
    let pids: Vec<_> = fs::read_to_string(&state_file)
        .expect("fixture process IDs")
        .lines()
        .map(|pid| pid.parse::<u32>().expect("valid process ID"))
        .collect();
    assert_eq!(pids.len(), 2, "root and descendant should both start");
    assert_ne!(pids[0], pids[1]);
    worker.join().expect("runner worker");
    fs::remove_dir_all(root).expect("cleanup fixture directory");
}

fn terminate_fixture_descendant(pids: &str) -> io::Result<()> {
    let pid = pids
        .lines()
        .nth(1)
        .or_else(|| pids.lines().next())
        .ok_or_else(|| io::Error::other("fixture descendant was not recorded"))?
        .parse::<u32>()
        .map_err(io::Error::other)?;
    terminate_process(pid)
}

#[cfg(unix)]
fn terminate_process(pid: u32) -> io::Result<()> {
    terminate_with(Command::new("kill").args(["-KILL", &pid.to_string()]))
}

#[cfg(windows)]
fn terminate_process(pid: u32) -> io::Result<()> {
    terminate_with(Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]))
}

fn terminate_with(command: &mut Command) -> io::Result<()> {
    if command.status()?.success() {
        Ok(())
    } else {
        Err(io::Error::other("fixture process termination failed"))
    }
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
