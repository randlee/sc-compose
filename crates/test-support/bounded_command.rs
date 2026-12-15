#![allow(
    dead_code,
    reason = "shared test helper is used by multiple test binaries"
)]
use std::io::{self, Read};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub fn drain_then_wait<T>(
    stdout: impl FnOnce() -> Vec<u8>,
    stderr: impl FnOnce() -> Vec<u8>,
    wait: impl FnOnce() -> T,
) -> (Vec<u8>, Vec<u8>, T) {
    let stdout = stdout();
    let stderr = stderr();
    let status = wait();
    (stdout, stderr, status)
}

/// Read continuously so a timed-out child can report output captured so far.
fn capture_pipe(mut pipe: impl Read, bytes: &Mutex<Vec<u8>>) -> std::io::Result<()> {
    let mut buffer = [0; 8192];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(count) => bytes
                .lock()
                .expect("captured output")
                .extend_from_slice(&buffer[..count]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

/// A ready result wins; the deadline is solely a failure guard.
///
/// The caller's polling cadence changes only how soon a completed child is
/// noticed and how much idle CPU is used. The completion result always comes
/// from `poll`; the deadline only selects the failure path. Tests control all
/// three callbacks, so no expected outcome depends on elapsed time.
pub fn wait_for_completion<T>(
    mut poll: impl FnMut() -> std::io::Result<Option<T>>,
    mut expired: impl FnMut() -> bool,
    mut pause: impl FnMut(),
) -> std::io::Result<Option<T>> {
    loop {
        if let Some(result) = poll()? {
            return Ok(Some(result));
        }
        if expired() {
            return Ok(None);
        }
        pause();
    }
}

pub fn run_command(command: &mut Command) -> Output {
    try_run_command(command).expect("bd spawn")
}

pub fn run_command_with_stdout(command: &mut Command, stdout: Stdio) -> Output {
    try_run(command, Some(stdout)).expect("bd spawn")
}

pub fn run_command_with_stdin(command: &mut Command, stdin: Stdio) -> Output {
    try_run_with_stdin(command, None, stdin).expect("bd spawn")
}

pub fn try_run_command(command: &mut Command) -> io::Result<Output> {
    try_run(command, None)
}

pub fn try_run_command_with_stdin(command: &mut Command, stdin: Stdio) -> io::Result<Output> {
    try_run_with_stdin(command, None, stdin)
}

#[allow(
    clippy::zombie_processes,
    reason = "a failed kill cannot be followed by a potentially unbounded wait"
)]
fn try_run(command: &mut Command, stdout: Option<Stdio>) -> io::Result<Output> {
    try_run_with_stdin(command, stdout, Stdio::null())
}

fn try_run_with_stdin(
    command: &mut Command,
    stdout: Option<Stdio>,
    stdin: Stdio,
) -> io::Result<Output> {
    let capture_stdout = stdout.is_none();
    command
        .stdin(stdin)
        .stdout(stdout.unwrap_or_else(Stdio::piped))
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    drop(child.stdin.take());
    let stderr = child.stderr.take().expect("piped bd stderr");
    let stdout_bytes = Arc::new(Mutex::new(Vec::new()));
    let stderr_bytes = Arc::new(Mutex::new(Vec::new()));
    let out = Arc::clone(&stdout_bytes);
    let err = Arc::clone(&stderr_bytes);
    let stdout_reader = capture_stdout.then(|| {
        let stdout = child.stdout.take().expect("piped bd stdout");
        std::thread::spawn(move || capture_pipe(stdout, &out))
    });
    let stderr_reader = std::thread::spawn(move || capture_pipe(stderr, &err));
    let started = Instant::now();
    let mut exited = None;
    // Keep child ownership here so the deadline path can kill it. The 10ms
    // pause is only a backoff; completion is decided by `try_wait` and reader
    // completion, never by the timer or polling interval.
    let status = wait_for_completion(
        || {
            if exited.is_none() {
                exited = child.try_wait()?;
            }
            Ok(exited.filter(|_| {
                stdout_reader
                    .as_ref()
                    .is_none_or(std::thread::JoinHandle::is_finished)
                    && stderr_reader.is_finished()
            }))
        },
        || started.elapsed() >= Duration::from_secs(600),
        || std::thread::sleep(Duration::from_millis(10)),
    );
    let status = match status {
        Ok(Some(status)) => status,
        failure => {
            let kill_error = child.kill().err();
            if kill_error.is_none() {
                let _ = child.wait();
            }
            // Never join unfinished readers: a descendant might still own a pipe.
            panic!(
                "command {command:?} did not complete within the 600s failure deadline: {failure:?}; kill: {kill_error:?}\nstdout: {}\nstderr: {}",
                String::from_utf8_lossy(&stdout_bytes.lock().expect("stdout snapshot")),
                String::from_utf8_lossy(&stderr_bytes.lock().expect("stderr snapshot"))
            );
        }
    };
    let (stdout, stderr, status) = drain_then_wait(
        || {
            if let Some(reader) = stdout_reader {
                reader.join().expect("bd stdout reader").expect("bd stdout");
            }
            std::mem::take(&mut *stdout_bytes.lock().expect("stdout capture"))
        },
        || {
            stderr_reader
                .join()
                .expect("bd stderr reader")
                .expect("bd stderr");
            std::mem::take(&mut *stderr_bytes.lock().expect("stderr capture"))
        },
        || status,
    );
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::{Command, Stdio};

    use super::try_run_command;

    #[test]
    fn bounded_children_receive_null_stdin() {
        let root = tempfile::tempdir().expect("temporary root");
        let input = root.path().join("stdin.txt");
        fs::write(&input, b"unexpected inherited input\n").expect("write input");

        #[cfg(unix)]
        let mut command = Command::new("cat");
        #[cfg(windows)]
        let mut command = {
            let mut command = Command::new("cmd.exe");
            command.args(["/d", "/c", "more"]);
            command
        };
        command.stdin(Stdio::from(
            fs::File::open(input).expect("open controlled input"),
        ));

        let output = try_run_command(&mut command).expect("run noninteractive child");
        assert!(output.status.success(), "{output:?}");
        assert!(
            !String::from_utf8_lossy(&output.stdout).contains("unexpected inherited input"),
            "child read configured input: {output:?}"
        );
    }
}
