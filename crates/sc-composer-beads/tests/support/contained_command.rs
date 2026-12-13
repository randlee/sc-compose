use std::io::{self, Read};
use std::process::{Command, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[cfg(windows)]
use process_wrap::std::JobObject;
#[cfg(unix)]
use process_wrap::std::ProcessGroup;
use process_wrap::std::{ChildWrapper, CommandWrap};

pub fn run_command(command: &mut Command) -> Output {
    try_run_command(command).expect("contained bd command")
}

pub fn try_run_command(command: &mut Command) -> io::Result<Output> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let description = format!("{command:?}");
    let placeholder = Command::new(command.get_program());
    let mut wrapped = CommandWrap::from(std::mem::replace(command, placeholder));
    #[cfg(unix)]
    wrapped.wrap(ProcessGroup::leader());
    #[cfg(windows)]
    wrapped.wrap(JobObject);
    let mut child = wrapped.spawn()?;
    let stdout = capture(child.stdout().take().expect("piped stdout"));
    let stderr = capture(child.stderr().take().expect("piped stderr"));
    let started = Instant::now();
    // This chain has exactly one containment wrapper. Poll its leader so a
    // pipe-holding descendant cannot delay termination after the leader exits.
    let status = crate::bounded_command::wait_for_completion(
        || child.inner_mut().try_wait(),
        || started.elapsed() >= Duration::from_secs(600),
        thread::yield_now,
    );
    terminate_and_wait(child.as_mut())?;
    let stdout = join_capture(stdout)?;
    let stderr = join_capture(stderr)?;
    let status = status?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::TimedOut,
            format!("{description} exceeded the failure deadline"),
        )
    })?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

fn terminate_and_wait(child: &mut dyn ChildWrapper) -> io::Result<()> {
    if let Err(error) = child.start_kill() {
        // ESRCH means the Unix group is already empty, not a live child whose
        // failure should be hidden. All other termination failures propagate.
        #[cfg(unix)]
        if error.raw_os_error() == Some(3) {
            child.wait()?;
            return Ok(());
        }
        return Err(error);
    }
    child.wait()?;
    Ok(())
}

fn capture(mut pipe: impl Read + Send + 'static) -> JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.read_to_end(&mut bytes)?;
        Ok(bytes)
    })
}

fn join_capture(reader: JoinHandle<io::Result<Vec<u8>>>) -> io::Result<Vec<u8>> {
    reader
        .join()
        .map_err(|panic| io::Error::other(format!("capture reader panicked: {panic:?}")))?
}
