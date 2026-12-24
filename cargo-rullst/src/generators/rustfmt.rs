//! Normalizes generated Rust with the installed `rustfmt` (edition 2024),
//! read from stdin, so the files a generator writes are those `cargo fmt`
//! would write. A `rustfmt` that does not finish within [`TIMEOUT`] is
//! killed with every process it started, so a broken toolchain can neither
//! hang a generator nor leave processes behind. An interrupted generator
//! (Ctrl-C) leaves none either; see `Watchdog` for Unix. On Windows rustfmt
//! stays in the console's group, which Ctrl-C ends as a whole.

#[cfg(unix)]
use super::dev::process::configure_group;
use super::dev::process::group::ProcessGroup;
use super::format_written::with_lf;
use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

/// How long one `rustfmt` run may take.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(10);
/// How often the child is checked for exit.
const POLL: Duration = Duration::from_millis(10);
/// How long after the deadline an exited rustfmt's pipes may take to close.
const DRAIN: Duration = Duration::from_secs(1);

/// Why a source was not formatted.
#[derive(Debug)]
pub(crate) enum FormatError {
    /// `rustfmt` could not be started (not installed, or not on `PATH`).
    Missing(io::Error),
    /// `rustfmt` did not finish within the time limit and was killed.
    TimedOut(Duration),
    /// `rustfmt` ran and refused the source, or its output was unreadable.
    Failed(String),
}

impl FormatError {
    /// Whether another file would fail the same way: `rustfmt` is missing
    /// or hangs, rather than refusing one source.
    pub(crate) fn is_unavailable(&self) -> bool {
        matches!(self, Self::Missing(_) | Self::TimedOut(_))
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(error) => write!(
                formatter,
                "rustfmt could not be started ({error}); install it with `rustup component add rustfmt`, which formats the generated Rust"
            ),
            Self::TimedOut(limit) => write!(
                formatter,
                "rustfmt did not finish within {} seconds and was stopped",
                limit.as_secs()
            ),
            Self::Failed(reason) => write!(
                formatter,
                "rustfmt could not format the generated Rust: {reason}"
            ),
        }
    }
}

impl std::error::Error for FormatError {}

/// `source` as `rustfmt --edition 2024` prints it.
pub(crate) fn formatted(source: &str) -> Result<String, FormatError> {
    formatted_with(OsStr::new("rustfmt"), source, TIMEOUT)
}

/// Programs that hung: a command waits for one only once, also when it
/// formats in more than one place.
static HUNG: Mutex<BTreeSet<OsString>> = Mutex::new(BTreeSet::new());

/// [`formatted`] with another program and time limit (the tests use stubs).
pub(crate) fn formatted_with(
    program: &OsStr,
    source: &str,
    timeout: Duration,
) -> Result<String, FormatError> {
    let hung = || HUNG.lock().unwrap_or_else(PoisonError::into_inner);
    if hung().contains(program) {
        return Err(FormatError::TimedOut(timeout));
    }
    let result = run_rustfmt(program, source, timeout);
    if matches!(result, Err(FormatError::TimedOut(_))) {
        hung().insert(program.to_owned());
    }
    let text = result?;
    // A broken rustfmt or wrapper must not empty a file.
    if text.trim().is_empty() && !source.trim().is_empty() {
        return Err(FormatError::Failed("it printed nothing".to_owned()));
    }
    Ok(text)
}

fn run_rustfmt(program: &OsStr, source: &str, timeout: Duration) -> Result<String, FormatError> {
    let mut command = Command::new(program);
    command
        .args([
            "--edition",
            "2024",
            "--emit",
            "stdout",
            "--config",
            "skip_children=true",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut run = Run::start(&mut command).map_err(FormatError::Missing)?;
    // Write and read on their own threads, which report through channels:
    // a child that stops reading, never exits or leaves a descendant holding
    // a pipe must not block this one past the deadline.
    let input = run.child.stdin.take();
    let bytes = source.as_bytes().to_vec();
    let written = in_background(move || match input {
        Some(mut input) => input.write_all(&bytes),
        None => Err(io::Error::other("rustfmt stdin unavailable")),
    });
    let output = run.child.stdout.take();
    let read = in_background(move || {
        let mut text = Vec::new();
        match output {
            Some(mut output) => output.read_to_end(&mut text).map(|_| text),
            None => Err(io::Error::other("rustfmt stdout unavailable")),
        }
    });
    let (written, read) = match (written, read) {
        (Ok(written), Ok(read)) => (written, read),
        (Err(error), _) | (_, Err(error)) => return Err(FormatError::Failed(error.to_string())),
    };
    let deadline = Instant::now() + timeout;
    let exited = loop {
        match run.exited() {
            Ok(true) => break true,
            Ok(false) if Instant::now() < deadline => thread::sleep(POLL),
            Ok(false) => break false,
            Err(error) => return Err(FormatError::Failed(error.to_string())),
        }
    };
    if !exited {
        return Err(FormatError::TimedOut(timeout));
    }
    // The pipes close when rustfmt exits; DRAIN covers reading what it
    // printed just before the deadline. A descendant that still holds one
    // is stopped with the group when `run` is dropped.
    let drained = deadline + DRAIN;
    let text = received(&read, drained, timeout);
    let written = text
        .is_ok()
        .then(|| received(&written, drained, timeout))
        .transpose();
    if matches!(&text, Err(error) if error.is_unavailable())
        || matches!(&written, Err(error) if error.is_unavailable())
    {
        run.stop();
    }
    let status = run
        .reap()
        .map_err(|error| FormatError::Failed(error.to_string()))?;
    if !status.success() {
        return Err(FormatError::Failed(format!("it exited with {status}")));
    }
    let text = text?;
    written?;
    String::from_utf8(text).map_err(|error| FormatError::Failed(error.to_string()))
}

/// A started rustfmt in a process group apart from the generator's. Unless it
/// was reaped after finishing, dropping it stops the group: rustfmt itself and
/// every process it started, such as the real rustfmt behind a wrapper script
/// or, on Windows, behind rustup's proxy.
///
/// On Windows the descendants are found through their parent, so one whose
/// parent already exited is not stopped. A process that leaves the group on
/// purpose is not stopped anywhere.
struct Run {
    child: Child,
    /// What [`Self::stop`] kills. On Unix the group is the watchdog's, or
    /// rustfmt's own without one.
    group: ProcessGroup,
    #[cfg(unix)]
    watchdog: Option<Watchdog>,
    /// The status, once `exited` has reaped rustfmt.
    status: Option<ExitStatus>,
}

/// Kills rustfmt when its generator ends first. Outside the terminal's group
/// rustfmt gets no Ctrl-C, and the generator, which that signal ends, runs no
/// destructor. So a shell leads the group that rustfmt starts in, and waits on
/// a pipe that only the generator holds: however the generator ends, the pipe
/// closes and the shell kills the group. It runs before rustfmt does, and a
/// rustfmt being started holds the pipe until it is in the group, so there is
/// no moment at which rustfmt runs unwatched.
#[cfg(unix)]
struct Watchdog(Child);

#[cfg(unix)]
impl Watchdog {
    /// `None` on a system without `sh`: rustfmt is then stopped at the time
    /// limit only.
    fn start() -> Option<Self> {
        let mut command = Command::new("sh");
        command
            .args(["-c", "read -r _; kill -KILL 0", "rustfmt-watchdog"])
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        configure_group(&mut command);
        command.spawn().ok().map(Self)
    }
}

#[cfg(unix)]
impl Drop for Watchdog {
    /// Gives the group ID up, so nothing may signal the group afterwards.
    fn drop(&mut self) {
        // `wait` closes the pipe, so the shell must be dead by then.
        let pipe = self.0.stdin.take();
        let _ = self.0.kill();
        let _ = self.0.wait();
        drop(pipe);
    }
}

impl Run {
    #[cfg(unix)]
    fn start(command: &mut Command) -> io::Result<Self> {
        use std::os::unix::process::CommandExt;
        let watchdog = Watchdog::start();
        let leader = watchdog.as_ref().map(|watchdog| watchdog.0.id());
        // Group 0 is a new one, led by rustfmt.
        command.process_group(leader.map_or(0, u32::cast_signed));
        let child = command.spawn()?;
        Ok(Self {
            group: ProcessGroup::new(leader.unwrap_or_else(|| child.id())),
            watchdog,
            child,
            status: None,
        })
    }

    // Windows finds the tree through the parent, without a group of its own.
    #[cfg(not(unix))]
    fn start(command: &mut Command) -> io::Result<Self> {
        let child = command.spawn()?;
        Ok(Self {
            group: ProcessGroup::new(child.id()),
            child,
            status: None,
        })
    }

    /// Whether rustfmt has exited. On Unix it is not reaped yet, so its
    /// process group ID cannot name another group while [`Self::stop`] may
    /// still use it.
    fn exited(&mut self) -> io::Result<bool> {
        #[cfg(unix)]
        if let Ok(exited) = ProcessGroup::new(self.child.id()).exit_observed() {
            return Ok(exited);
        }
        self.reap_if_exited()
    }

    /// [`Self::exited`] where an exit cannot be observed without reaping
    /// rustfmt. On Unix that gives its group up: only a rustfmt that still
    /// runs is stopped with the processes it started.
    fn reap_if_exited(&mut self) -> io::Result<bool> {
        self.status = self.child.try_wait()?;
        #[cfg(unix)]
        if self.status.is_some() {
            self.watchdog = None;
            self.group.disarm();
        }
        Ok(self.status.is_some())
    }

    /// Kills the whole group once.
    fn stop(&mut self) {
        self.group.finish();
    }

    /// The status of an exited rustfmt.
    fn reap(&mut self) -> io::Result<ExitStatus> {
        #[cfg(unix)]
        {
            self.watchdog = None;
        }
        if let Some(status) = self.status {
            self.group.disarm();
            return Ok(status);
        }
        let status = self.child.wait()?;
        self.group.disarm();
        Ok(status)
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        if self.group.is_armed() {
            self.group.finish();
            #[cfg(unix)]
            {
                self.watchdog = None;
            }
            // The group is gone; these cover a system without `kill` or
            // `taskkill`, where at least rustfmt itself is stopped.
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// Runs `work` on its own thread; the receiver gets its result.
fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<mpsc::Receiver<io::Result<T>>> {
    let (sent, received) = mpsc::channel();
    thread::Builder::new()
        .name("rustfmt-pipe".to_owned())
        .spawn(move || {
            let _ = sent.send(work());
        })?;
    Ok(received)
}

/// The result of a pipe thread, waiting no later than `deadline`.
fn received<T>(
    receiver: &mpsc::Receiver<io::Result<T>>,
    deadline: Instant,
    timeout: Duration,
) -> Result<T, FormatError> {
    match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(result) => result.map_err(|error| FormatError::Failed(error.to_string())),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(FormatError::TimedOut(timeout)),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(FormatError::Failed(
            "a rustfmt pipe thread stopped".to_owned(),
        )),
    }
}

/// Formats the files of one generation: after rustfmt is found missing or
/// hangs once, the remaining files are written as rendered without starting
/// it again, and [`Self::problem`] reports the first reason, once.
pub(crate) struct Batch {
    program: OsString,
    timeout: Duration,
    unavailable: bool,
    problem: Option<FormatError>,
}

impl Batch {
    pub(crate) fn new() -> Self {
        Self::with_program(OsStr::new("rustfmt"), TIMEOUT)
    }

    pub(crate) fn with_program(program: &OsStr, timeout: Duration) -> Self {
        Self {
            program: program.to_owned(),
            timeout,
            unavailable: false,
            problem: None,
        }
    }

    /// `source` formatted, or unchanged when rustfmt cannot format it.
    pub(crate) fn format(&mut self, source: String) -> String {
        if self.unavailable {
            return source;
        }
        match formatted_with(&self.program, &source, self.timeout) {
            Ok(text) => text,
            Err(error) => {
                self.unavailable = error.is_unavailable();
                self.problem.get_or_insert(error);
                source
            }
        }
    }

    /// Whether `source`, which has LF, is already as rustfmt prints it, apart
    /// from the line ending a `newline_style` asks for. `false` when
    /// rustfmt cannot say; only a missing or stuck rustfmt is a problem to
    /// report, not a source it refuses.
    pub(crate) fn is_formatted(&mut self, source: &str) -> bool {
        if self.unavailable {
            return false;
        }
        match formatted_with(&self.program, source, self.timeout) {
            Ok(text) => with_lf(&text) == source,
            Err(error) => {
                if error.is_unavailable() {
                    self.unavailable = true;
                    self.problem.get_or_insert(error);
                }
                false
            }
        }
    }

    /// The first reason a file was left unformatted, if any.
    pub(crate) fn problem(&self) -> Option<&FormatError> {
        self.problem.as_ref()
    }
}

#[cfg(test)]
#[path = "rustfmt_tests.rs"]
mod tests;
