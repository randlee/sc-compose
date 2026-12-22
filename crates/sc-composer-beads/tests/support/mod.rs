use std::collections::VecDeque;
use std::io;
use std::sync::Mutex;
use std::time::Duration;

use sc_composer_beads::{CommandSpec, ProcessOutput, ProcessRunner};

#[path = "../../../test-support/fs_fixture.rs"]
mod fs_fixture;
pub use fs_fixture::{TempRoot, temp_root};

#[derive(Debug)]
pub struct FnRunner<F>(pub F);

impl<F> ProcessRunner for FnRunner<F>
where
    F: Fn(&CommandSpec) -> io::Result<ProcessOutput>,
{
    fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
        (self.0)(spec)
    }
}

pub trait TestProcessOutput {
    fn test_ok(stdout: &str) -> ProcessOutput;
    fn test_failed(status: Option<i32>, stdout: &str, stderr: &str) -> ProcessOutput;
    fn test_spawn_err(kind: io::ErrorKind, message: &str) -> io::Error;
}

impl TestProcessOutput for ProcessOutput {
    fn test_ok(stdout: &str) -> ProcessOutput {
        Self {
            exit_status: Some(0),
            stdout: stdout.to_owned(),
            stderr: String::new(),
            elapsed: Duration::ZERO,
        }
    }

    fn test_failed(status: Option<i32>, stdout: &str, stderr: &str) -> ProcessOutput {
        Self {
            exit_status: status,
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
            elapsed: Duration::ZERO,
        }
    }

    fn test_spawn_err(kind: io::ErrorKind, message: &str) -> io::Error {
        io::Error::new(kind, message.to_owned())
    }
}

#[derive(Debug)]
pub struct FakeRunner {
    outputs: Mutex<VecDeque<io::Result<ProcessOutput>>>,
    pub calls: Mutex<Vec<CommandSpec>>,
}

impl FakeRunner {
    pub fn new(outputs: impl IntoIterator<Item = ProcessOutput>) -> Self {
        Self::with_results(outputs.into_iter().map(Ok))
    }

    pub fn with_results(outputs: impl IntoIterator<Item = io::Result<ProcessOutput>>) -> Self {
        Self {
            outputs: Mutex::new(outputs.into_iter().collect()),
            calls: Mutex::new(Vec::new()),
        }
    }

    /// Returns a snapshot of the recorded process calls.
    ///
    /// # Panics
    ///
    /// Panics if the calls mutex is poisoned.
    pub fn calls(&self) -> Vec<CommandSpec> {
        self.calls.lock().expect("calls lock").clone()
    }
}

impl ProcessRunner for FakeRunner {
    fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
        self.calls.lock().expect("calls lock").push(spec.clone());
        self.outputs
            .lock()
            .expect("outputs lock")
            .pop_front()
            .expect("unexpected Beads process call")
    }
}

#[must_use]
pub fn out(status: Option<i32>, stdout: &str) -> ProcessOutput {
    if status == Some(0) {
        ProcessOutput::test_ok(stdout)
    } else {
        ProcessOutput::test_failed(status, stdout, "")
    }
}

#[must_use]
pub fn ok(stdout: &str) -> ProcessOutput {
    ProcessOutput::test_ok(stdout)
}

#[must_use]
pub fn parent() -> ProcessOutput {
    ok(r#"[{"id":"proj-1"}]"#)
}
