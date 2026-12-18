//! The owned-terminal runner every hub write reuses (#46; #47, #48, #50, #51, #52 too).
//!
//! Plain mode runs a read as a child process and captures stdout and stderr. Tty
//! mode runs a write in a PTY the app opens itself (`alacritty_terminal::tty`,
//! ADR 0003), so a `[y/N]` or a secret prompt works. Nothing goes through core's
//! `run` or `send`: a secret typed into a run never crosses the socket. The log
//! gets the subcommand, the mode and the exit code, never a byte in or out.
//!
//! Blocking: call it on the background executor.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::tty::{self, ChildEvent, EventedPty, Options, Pty, Shell};
use aval_desktop_core::hub_run::{Outcome, plain_text};

/// How a job runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A read: a child process, stdout and stderr captured apart.
    Plain,
    /// A write that may ask: a PTY the app owns.
    Tty,
}

/// One run of `aval` (or, in tests, any program).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub args: Vec<String>,
    pub mode: Mode,
    /// Where it runs; none is the app's folder.
    pub cwd: Option<PathBuf>,
    /// Written to a Tty run as it starts: the yes of a `[y/N]` the dialog confirmed.
    pub input: Vec<u8>,
}

impl Job {
    pub fn plain(args: Vec<String>) -> Job {
        Job {
            args,
            mode: Mode::Plain,
            cwd: None,
            input: Vec::new(),
        }
    }

    pub fn tty(args: Vec<String>) -> Job {
        Job {
            mode: Mode::Tty,
            ..Job::plain(args)
        }
    }

    /// The answer typed in as the run starts, as `"y\n"`.
    pub fn answer(mut self, answer: &str) -> Job {
        self.input = answer.as_bytes().to_vec();
        self
    }

    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Job {
        self.cwd = Some(cwd.into());
        self
    }
}

/// What a dialog runs a job with; tests fake it.
pub type Runner = Arc<dyn Fn(&Job) -> Outcome + Send + Sync>;

/// The real runner: `aval` as Resumen finds it.
pub fn real() -> Runner {
    Arc::new(|job| match super::reads::aval_path() {
        Ok(aval) => run(&aval, job),
        Err(why) => Outcome {
            code: None,
            stdout: String::new(),
            stderr: why,
        },
    })
}

/// The environment every run gets: English text for the parsers, no colour.
fn env() -> [(&'static str, &'static str); 3] {
    [
        ("LC_ALL", "C"),
        ("NO_COLOR", "1"),
        ("TERM", "xterm-256color"),
    ]
}

/// Runs `job` to its end. A Tty run's input is its `input`; its text is the screen's,
/// escapes removed.
pub fn run(program: &Path, job: &Job) -> Outcome {
    match job.mode {
        Mode::Plain => plain(program, job),
        Mode::Tty => match tty(program, job) {
            Ok(run) => run.wait(|_| {}),
            Err(why) => log(job, failed(why)),
        },
    }
}

/// The subcommand only: the rest of the args may name a file or a server.
fn subcommand(job: &Job) -> String {
    job.args.first().cloned().unwrap_or_default()
}

fn log(job: &Job, out: Outcome) -> Outcome {
    log_end(&subcommand(job), job.mode, &out);
    out
}

fn log_end(subcommand: &str, mode: Mode, out: &Outcome) {
    tracing::info!("hub run: {subcommand} {mode:?} exit {:?}", out.code);
}

fn failed(why: String) -> Outcome {
    Outcome {
        code: None,
        stdout: String::new(),
        stderr: why,
    }
}

fn plain(program: &Path, job: &Job) -> Outcome {
    let mut cmd = Command::new(program);
    cmd.args(&job.args).envs(env()).stdin(Stdio::null());
    if let Some(cwd) = &job.cwd {
        cmd.current_dir(cwd);
    }
    let out = match cmd.output() {
        Ok(out) => Outcome {
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        },
        Err(e) => failed(e.to_string()),
    };
    log(job, out)
}

/// A Tty run in progress.
pub struct Tty {
    pty: Pty,
    input: Input,
    subcommand: String,
}

/// The keyboard of a Tty run: what is sent is never logged.
#[derive(Clone)]
pub struct Input(Arc<File>);

impl Input {
    pub fn send(&self, bytes: &[u8]) -> io::Result<()> {
        (&*self.0).write_all(bytes)
    }
}

/// Starts `job` in a new PTY and types its `input`.
pub fn tty(program: &Path, job: &Job) -> Result<Tty, String> {
    let options = Options {
        shell: Some(Shell::new(
            program.to_string_lossy().into_owned(),
            job.args.clone(),
        )),
        working_directory: job.cwd.clone(),
        drain_on_exit: true,
        env: env()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<HashMap<_, _>>(),
    };
    let size = WindowSize {
        num_lines: 30,
        num_cols: 100,
        cell_width: 8,
        cell_height: 16,
    };
    let pty = tty::new(&options, size, 0).map_err(|e| e.to_string())?;
    // `tty::new` leaves the master non-blocking; the reader here blocks.
    let fd = pty.file().as_raw_fd();
    // SAFETY: `fd` is the open master of `pty`, which outlives this call.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        libc::fcntl(fd, libc::F_SETFL, flags & !libc::O_NONBLOCK);
    }
    let input = Input(Arc::new(pty.file().try_clone().map_err(|e| e.to_string())?));
    if !job.input.is_empty() {
        input.send(&job.input).map_err(|e| e.to_string())?;
    }
    Ok(Tty {
        pty,
        input,
        subcommand: subcommand(job),
    })
}

impl Tty {
    pub fn input(&self) -> Input {
        self.input.clone()
    }

    /// Reads until the program closes the terminal, then waits for its exit code.
    /// `on_output` sees each chunk as it comes (the dialog's live view).
    pub fn wait(mut self, mut on_output: impl FnMut(&[u8])) -> Outcome {
        let mut screen = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            match self.pty.file().read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    screen.extend_from_slice(&buf[..n]);
                    on_output(&buf[..n]);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                // EIO: every end of the terminal closed, the program is gone.
                Err(_) => break,
            }
        }
        let out = Outcome {
            code: self.exit_code(),
            stdout: plain_text(&screen),
            stderr: String::new(),
        };
        log_end(&self.subcommand, Mode::Tty, &out);
        out
    }

    /// The program's exit code; none if it was killed or does not say within 5 s.
    fn exit_code(&mut self) -> Option<i32> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Some(ChildEvent::Exited(status)) = self.pty.next_child_event() {
                return status.and_then(|s| s.code());
            }
            thread::sleep(Duration::from_millis(10));
        }
        None
    }
}
