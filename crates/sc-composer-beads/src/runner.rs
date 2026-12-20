//! Direct executable invocation without a shell.

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use process_wrap::std::{ChildWrapper, CommandWrap, JobObject};
#[cfg(unix)]
use process_wrap::std::{ChildWrapper, CommandWrap, ProcessGroup};

/// Maximum bytes retained per legacy `bd` stream and graph diagnostic stderr.
///
/// The runner terminates its contained process tree when this limit is exceeded,
/// rather than allowing an untrusted subprocess to consume unbounded memory.
pub const PROCESS_OUTPUT_LIMIT_BYTES: usize = 64 * 1024;

/// Maximum graph JSON stdout capture; diagnostic stderr retains the legacy cap.
pub const GRAPH_OUTPUT_LIMIT_BYTES: usize = 16 * 1024 * 1024;

const OUTPUT_LIMIT_ERROR_MARKER: &str = "sc-composer-beads process output limit exceeded";
pub(crate) const DEFAULT_BD: &str = "bd";

pub(crate) fn excerpt(value: &str) -> String {
    value.chars().take(16 * 1024).collect()
}

/// One direct process invocation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandSpec {
    /// Executable path or executable name.
    pub executable: PathBuf,
    /// Arguments excluding the executable.
    pub args: Vec<String>,
    /// Process working directory.
    pub working_directory: PathBuf,
}

impl CommandSpec {
    /// Return the complete direct argv evidence.
    #[must_use]
    pub fn argv(&self) -> Vec<String> {
        std::iter::once(self.executable.to_string_lossy().into_owned())
            .chain(self.args.iter().cloned())
            .collect()
    }
}

/// Captured result from one direct process invocation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcessOutput {
    /// Process exit status, if the process started.
    pub exit_status: Option<i32>,
    /// Captured standard output.
    pub stdout: String,
    /// Captured standard error.
    pub stderr: String,
    /// Process wall-clock duration.
    pub elapsed: Duration,
}

impl ProcessOutput {
    /// Stderr, or stdout when stderr is blank: the text that explains a failed run.
    pub(crate) fn diagnostic(&self) -> &str {
        if self.stderr.trim().is_empty() {
            &self.stdout
        } else {
            &self.stderr
        }
    }

    pub(crate) fn presented(&self, from: &str, to: &str) -> Self {
        Self {
            stdout: self.stdout.replace(from, to),
            stderr: self.stderr.replace(from, to),
            ..self.clone()
        }
    }
}

/// Executes a direct command for a Beads operation.
pub trait ProcessRunner {
    /// Run `spec` directly and capture its bounded outcome.
    ///
    /// On a per-stream output-cap breach, the production runner terminates the
    /// contained process tree before returning an error. Unix uses a dedicated
    /// process group and Windows uses a Job Object.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the executable could not be started or its
    /// output could not be captured.
    fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput>;

    /// Run a graph JSON command with bounded graph output capture.
    ///
    /// The default preserves existing custom runners. The production runner
    /// permits up to 16 MiB of graph stdout and 64 KiB of diagnostic stderr,
    /// with the same process-tree containment as [`Self::run`].
    ///
    /// # Errors
    /// Returns an I/O error on spawn, capture failure, or output-cap overflow.
    fn run_graph(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
        self.run(spec)
    }
}

/// Production runner backed by [`std::process::Command`].
#[derive(Clone, Copy, Debug, Default)]
pub struct StdProcessRunner;

impl ProcessRunner for StdProcessRunner {
    fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
        run_bounded(spec, PROCESS_OUTPUT_LIMIT_BYTES)
    }

    fn run_graph(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
        run_bounded(spec, GRAPH_OUTPUT_LIMIT_BYTES)
    }
}

fn run_bounded(spec: &CommandSpec, stdout_limit: usize) -> io::Result<ProcessOutput> {
    let started = Instant::now();
    let child = spawn_contained(spec)?;
    capture_child(child, started, stdout_limit).map_err(|error| {
        if output_limit_bytes(&error).is_some() {
            error
        } else {
            post_spawn_error(error)
        }
    })
}

fn capture_child(
    mut child: Box<dyn ChildWrapper>,
    started: Instant,
    stdout_limit: usize,
) -> io::Result<ProcessOutput> {
    let stdout = child
        .stdout()
        .take()
        .ok_or_else(|| io::Error::other(crate::error::messages::CHILD_STDOUT_UNCAPTURED))?;
    let stderr = child
        .stderr()
        .take()
        .ok_or_else(|| io::Error::other(crate::error::messages::CHILD_STDERR_UNCAPTURED))?;
    let (capture_sender, capture_receiver) = mpsc::channel();
    let stdout_reader = spawn_capture(
        stdout,
        StreamKind::Stdout,
        capture_sender.clone(),
        stdout_limit,
    );
    let stderr_reader = spawn_capture(
        stderr,
        StreamKind::Stderr,
        capture_sender,
        PROCESS_OUTPUT_LIMIT_BYTES,
    );

    let mut capture = CaptureTracker::new();
    let mut terminated_for_limit = false;
    while !capture.is_complete() {
        if let Ok(event) = capture_receiver.recv() {
            capture.observe(event);
        } else {
            terminate_capture_failure(true, child.as_mut(), &mut terminated_for_limit)?;
            break;
        }

        terminate_capture_failure(
            capture.requires_contained_termination(),
            child.as_mut(),
            &mut terminated_for_limit,
        )?;
    }

    let (stdout, stderr) = capture.finish(stdout_reader, stderr_reader)?;
    debug_assert!(
        !terminated_for_limit,
        "a contained termination must have a capture failure result"
    );
    Ok(ProcessOutput {
        exit_status: child.wait()?.code(),
        stdout: String::from_utf8_lossy(&stdout.bytes).into_owned(),
        stderr: String::from_utf8_lossy(&stderr.bytes).into_owned(),
        elapsed: started.elapsed(),
    })
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct PostSpawnError(#[source] io::Error);

pub(crate) fn post_spawn_error(error: io::Error) -> io::Error {
    io::Error::new(error.kind(), PostSpawnError(error))
}

pub(crate) fn is_post_spawn_error(error: &io::Error) -> bool {
    matches!(error.get_ref(), Some(source) if source.is::<PostSpawnError>())
}

fn configure_command(command: &mut Command, spec: &CommandSpec) {
    command
        .args(&spec.args)
        .current_dir(&spec.working_directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
}

fn terminate_capture_failure(
    requires_termination: bool,
    child: &mut dyn ChildWrapper,
    terminated: &mut bool,
) -> io::Result<()> {
    if requires_termination && !*terminated {
        child.start_kill()?;
        child.wait()?;
        *terminated = true;
    }
    Ok(())
}

fn spawn_contained(spec: &CommandSpec) -> io::Result<Box<dyn ChildWrapper>> {
    let mut command =
        CommandWrap::with_new(&spec.executable, |command| configure_command(command, spec));
    #[cfg(unix)]
    command.wrap(ProcessGroup::leader());
    #[cfg(windows)]
    command.wrap(JobObject);
    command.spawn()
}

#[derive(Debug)]
struct CapturedStream {
    bytes: Vec<u8>,
    exceeded: bool,
}

#[derive(Clone, Copy, Debug)]
enum StreamKind {
    Stdout,
    Stderr,
}

enum CaptureEvent {
    ExceededLimit(usize),
    Completed(StreamKind, io::Result<CapturedStream>),
}

struct CaptureTracker {
    limit_exceeded: bool,
    limit_bytes: usize,
    stdout: Option<io::Result<CapturedStream>>,
    stderr: Option<io::Result<CapturedStream>>,
}

impl CaptureTracker {
    fn new() -> Self {
        Self {
            limit_exceeded: false,
            limit_bytes: PROCESS_OUTPUT_LIMIT_BYTES,
            stdout: None,
            stderr: None,
        }
    }

    fn observe(&mut self, event: CaptureEvent) {
        match event {
            CaptureEvent::ExceededLimit(limit) => {
                self.limit_bytes = limit;
                self.limit_exceeded = true;
            }
            CaptureEvent::Completed(stream_kind, captured) => {
                self.limit_exceeded |= captured.as_ref().is_ok_and(|stream| stream.exceeded);
                match stream_kind {
                    StreamKind::Stdout => self.stdout = Some(captured),
                    StreamKind::Stderr => self.stderr = Some(captured),
                }
            }
        }
    }

    fn is_complete(&self) -> bool {
        self.stdout.is_some() && self.stderr.is_some()
    }

    fn requires_contained_termination(&self) -> bool {
        self.limit_exceeded
            || self.stdout.as_ref().is_some_and(Result::is_err)
            || self.stderr.as_ref().is_some_and(Result::is_err)
    }

    fn finish(
        self,
        stdout_reader: thread::JoinHandle<()>,
        stderr_reader: thread::JoinHandle<()>,
    ) -> io::Result<(CapturedStream, CapturedStream)> {
        // Join both before propagating either panic; neither thread is detached.
        if stdout_reader.join().is_err() | stderr_reader.join().is_err() {
            return Err(io::Error::other("child output reader panicked"));
        }

        if self.limit_exceeded {
            return Err(output_limit_error(self.limit_bytes));
        }

        let stdout = self
            .stdout
            .expect("stdout completion checked before capture finalization")?;
        let stderr = self
            .stderr
            .expect("stderr completion checked before capture finalization")?;
        Ok((stdout, stderr))
    }
}

fn spawn_capture<R>(
    stream: R,
    stream_kind: StreamKind,
    capture_sender: mpsc::Sender<CaptureEvent>,
    limit_bytes: usize,
) -> thread::JoinHandle<()>
where
    R: Read + Send + 'static,
{
    thread::spawn(move || {
        let captured = capture_stream(stream, &capture_sender, limit_bytes);
        let _ = capture_sender.send(CaptureEvent::Completed(stream_kind, captured));
    })
}

fn capture_stream<R>(
    mut stream: R,
    capture_sender: &mpsc::Sender<CaptureEvent>,
    limit_bytes: usize,
) -> io::Result<CapturedStream>
where
    R: Read,
{
    let mut bytes = Vec::with_capacity(PROCESS_OUTPUT_LIMIT_BYTES.min(limit_bytes));
    let mut exceeded = false;
    let mut buffer = [0_u8; 8 * 1024];
    loop {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            return Ok(CapturedStream { bytes, exceeded });
        }
        let remaining = limit_bytes.saturating_sub(bytes.len());
        let retained = read.min(remaining);
        bytes.extend_from_slice(&buffer[..retained]);
        if retained < read && !exceeded {
            exceeded = true;
            let _ = capture_sender.send(CaptureEvent::ExceededLimit(limit_bytes));
        }
    }
}

#[derive(Debug)]
struct OutputLimitError(usize);

impl std::fmt::Display for OutputLimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(OUTPUT_LIMIT_ERROR_MARKER)
    }
}

impl std::error::Error for OutputLimitError {}

fn output_limit_error(limit: usize) -> io::Error {
    io::Error::other(OutputLimitError(limit))
}

#[cfg(test)]
pub(crate) fn process_output_limit_error() -> io::Error {
    output_limit_error(PROCESS_OUTPUT_LIMIT_BYTES)
}

pub(crate) fn output_limit_bytes(error: &io::Error) -> Option<usize> {
    error
        .get_ref()
        .and_then(|source| source.downcast_ref::<OutputLimitError>())
        .map(|source| source.0)
        .or_else(|| {
            (error.kind() == io::ErrorKind::Other && error.to_string() == OUTPUT_LIMIT_ERROR_MARKER)
                .then_some(PROCESS_OUTPUT_LIMIT_BYTES)
        })
}

pub(crate) fn classify_process_error(
    error: io::Error,
    stage: crate::BeadStage,
    executable: &Path,
    presented_message: Option<String>,
) -> crate::BeadComposeError {
    let executable = executable.display();
    if let Some(limit_bytes) = output_limit_bytes(&error) {
        crate::error::process_output_limit(stage, limit_bytes)
    } else if is_post_spawn_error(&error) {
        crate::codes::beads_bd_capture_failed(executable, &error).with_source(error)
    } else if error.kind() == io::ErrorKind::InvalidInput {
        let message = presented_message.unwrap_or_else(|| error.to_string());
        crate::codes::beads_process_argument_invalid(executable, message)
    } else {
        crate::codes::beads_bd_unavailable(executable)
    }
}

#[cfg(test)]
pub(crate) fn controlled_capture_failure() -> io::Error {
    post_spawn_error(io::Error::other("controlled capture failure"))
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read, Write};
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::{io, thread};

    use super::{
        CaptureEvent, CaptureTracker, CapturedStream, PROCESS_OUTPUT_LIMIT_BYTES, StreamKind,
        capture_stream, spawn_capture,
    };

    const FAKE_BD_STDIN_MARKER: &str = "FAKE_BD_STDIN=";

    #[test]
    #[ignore = "invoked as a child executable by production_runner_gives_bd_null_stdin"]
    fn fake_bd_reads_stdin_and_reports_size() {
        let mut input = Vec::new();
        io::stdin()
            .read_to_end(&mut input)
            .expect("read fake bd stdin");
        println!("{FAKE_BD_STDIN_MARKER}{input:?}");
    }

    #[test]
    #[ignore = "invoked with an open stdin pipe by production_runner_gives_bd_null_stdin"]
    fn child_runs_production_runner_with_null_stdin() {
        use crate::{CommandSpec, ProcessRunner, StdProcessRunner};

        let executable = std::env::current_exe().expect("test executable");
        let spec = CommandSpec {
            executable: executable.clone(),
            args: vec![
                String::from("--ignored"),
                String::from("--exact"),
                String::from("runner::tests::fake_bd_reads_stdin_and_reports_size"),
                String::from("--nocapture"),
            ],
            working_directory: std::env::current_dir().expect("working directory"),
        };
        let output = StdProcessRunner.run(&spec).expect("run fake bd");
        assert_eq!(output.exit_status, Some(0), "{output:?}");
        assert!(
            output.stdout.contains(&format!("{FAKE_BD_STDIN_MARKER}[]")),
            "fake bd did not report empty stdin: {output:?}"
        );
        println!("PRODUCTION_RUNNER_NULL_STDIN_COMPLETED");
    }

    #[test]
    fn production_runner_gives_bd_null_stdin() {
        let mut command = Command::new(std::env::current_exe().expect("test executable"));
        command
            .args([
                "--ignored",
                "--exact",
                "runner::tests::child_runs_production_runner_with_null_stdin",
                "--nocapture",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("spawn isolated runner test");
        let mut held_stdin = child.stdin.take().expect("child stdin pipe");
        held_stdin
            .write_all(b"INHERITED")
            .expect("write controlled parent stdin payload");
        drop(held_stdin);
        let output = child
            .wait_with_output()
            .expect("collect isolated runner test output");
        assert!(
            output.status.success()
                && String::from_utf8_lossy(&output.stdout)
                    .contains("PRODUCTION_RUNNER_NULL_STDIN_COMPLETED"),
            "production runner failed to isolate bd stdin: {output:?}"
        );
    }

    #[test]
    fn capture_stream_retains_only_the_hard_limit_and_reports_overflow() {
        let (sender, receiver) = mpsc::channel();
        let stream = Cursor::new(vec![b'x'; PROCESS_OUTPUT_LIMIT_BYTES + 1]);

        let captured =
            capture_stream(stream, &sender, PROCESS_OUTPUT_LIMIT_BYTES).expect("capture stream");

        assert!(captured.exceeded);
        assert_eq!(captured.bytes.len(), PROCESS_OUTPUT_LIMIT_BYTES);
        assert!(matches!(
            receiver.try_recv(),
            Ok(CaptureEvent::ExceededLimit(PROCESS_OUTPUT_LIMIT_BYTES))
        ));
    }

    #[test]
    fn bounded_process_output_failure_has_a_distinct_internal_marker() {
        let limited = super::output_limit_error(123);
        let ordinary = std::io::Error::other("ordinary failure");
        assert_eq!(super::output_limit_bytes(&limited), Some(123));
        assert_eq!(super::output_limit_bytes(&ordinary), None);
        let classified = super::classify_process_error(
            limited,
            crate::BeadStage::Validate,
            std::path::Path::new("bd"),
            None,
        );
        assert_eq!(
            classified.message(),
            crate::error::process_output_limit(crate::BeadStage::Validate, 123).message(),
        );
    }

    #[test]
    fn disconnected_capture_receiver_is_directly_observable() {
        let (sender, receiver) = mpsc::channel::<CaptureEvent>();
        drop(sender);

        assert!(matches!(
            receiver.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
    }

    #[test]
    fn actual_reader_panic_is_reported_after_both_threads_finish() {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        struct PanickingReader;
        impl io::Read for PanickingReader {
            fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
                panic!("controlled capture reader panic");
            }
        }

        struct GatedReader {
            release: mpsc::Receiver<()>,
            started: mpsc::Sender<()>,
            finished: Arc<AtomicBool>,
        }
        impl io::Read for GatedReader {
            fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
                self.started
                    .send(())
                    .expect("signal controlled reader start");
                self.release.recv().expect("release controlled reader");
                self.finished.store(true, Ordering::SeqCst);
                Ok(0)
            }
        }

        let (event_sender, _event_receiver) = mpsc::channel();
        let stdout_reader = spawn_capture(
            PanickingReader,
            StreamKind::Stdout,
            event_sender.clone(),
            PROCESS_OUTPUT_LIMIT_BYTES,
        );
        let finished = Arc::new(AtomicBool::new(false));
        let (release_sender, release_receiver) = mpsc::channel();
        let (started_sender, started_receiver) = mpsc::channel();
        let stderr_reader = spawn_capture(
            GatedReader {
                release: release_receiver,
                started: started_sender,
                finished: Arc::clone(&finished),
            },
            StreamKind::Stderr,
            event_sender,
            PROCESS_OUTPUT_LIMIT_BYTES,
        );
        let (result_sender, result_receiver) = mpsc::channel();
        let join_worker = thread::spawn(move || {
            let result = CaptureTracker::new().finish(stdout_reader, stderr_reader);
            result_sender.send(result).expect("send joined result");
        });

        // The stderr reader stays blocked on controlled input until the test
        // explicitly releases it, so completion cannot precede both joins.
        started_receiver
            .recv()
            .expect("controlled stderr reader started");
        assert!(matches!(
            result_receiver.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        release_sender.send(()).expect("release stderr reader");
        let result = result_receiver.recv().expect("both capture readers joined");
        join_worker.join().expect("join coordinator");

        assert_eq!(
            result
                .expect_err("panicking reader must become an io error")
                .to_string(),
            "child output reader panicked"
        );
        assert!(finished.load(Ordering::SeqCst));
    }

    #[test]
    fn output_completion_waits_for_both_streams() {
        let mut capture = CaptureTracker::new();
        capture.observe(CaptureEvent::Completed(
            StreamKind::Stdout,
            Ok(CapturedStream {
                bytes: b"stdout".to_vec(),
                exceeded: false,
            }),
        ));

        assert!(!capture.requires_contained_termination());
        assert!(!capture.is_complete());

        capture.observe(CaptureEvent::Completed(
            StreamKind::Stderr,
            Ok(CapturedStream {
                bytes: b"stderr".to_vec(),
                exceeded: false,
            }),
        ));

        assert!(capture.is_complete());
        assert!(!capture.requires_contained_termination());
    }

    #[test]
    fn cap_breach_and_reader_failure_require_contained_termination() {
        let mut cap_breach = CaptureTracker::new();
        cap_breach.observe(CaptureEvent::ExceededLimit(PROCESS_OUTPUT_LIMIT_BYTES));
        assert!(cap_breach.limit_exceeded);
        assert!(cap_breach.requires_contained_termination());

        let mut reader_failure = CaptureTracker::new();
        reader_failure.observe(CaptureEvent::Completed(
            StreamKind::Stdout,
            Err(std::io::Error::other("synthetic read failure")),
        ));
        assert!(!reader_failure.limit_exceeded);
        assert!(reader_failure.requires_contained_termination());
    }

    #[test]
    fn diagnostic_prefers_nonblank_stderr() {
        let mut output = super::ProcessOutput {
            exit_status: Some(1),
            stdout: "stdout".into(),
            stderr: String::new(),
            elapsed: std::time::Duration::ZERO,
        };
        assert_eq!(output.diagnostic(), "stdout");
        output.stderr = " \n\t".into();
        assert_eq!(output.diagnostic(), "stdout");
        output.stderr = "stderr".into();
        assert_eq!(output.diagnostic(), "stderr");
    }
}
