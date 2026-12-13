//! `path:line` links under the pointer and the click that opens them (#16).

use std::collections::HashMap;
use std::env;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

use aval_desktop_protocol::spawn::login_env;

use crate::features::settings::store::{Store, config_path};

use aval_desktop_core::terminal::links::{Found, Link, Roots, resolve, scan};
use aval_desktop_core::terminal::select::{Lines, Pos};

/// Where the paths of a terminal are looked for.
#[derive(Clone, Debug)]
pub struct Ctx {
    pub cwd: String,
    pub root: String,
    pub home: Option<String>,
}

/// A link and the file it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub line: usize,
    pub link: Link,
    pub found: Found,
}

/// The link under `at`, if any.
pub fn hit_at(
    lines: &impl Lines,
    at: Pos,
    ctx: &Ctx,
    exists: impl Fn(&str) -> bool,
) -> Option<Hit> {
    let row = lines.line(at.line)?;
    let cells: Vec<char> = row.cells.iter().map(|c| c.ch).collect();
    let link = scan(&cells)
        .into_iter()
        .find(|l| (l.start..l.start + l.len).contains(&at.col))?;
    let roots = Roots {
        cwd: &ctx.cwd,
        root: &ctx.root,
        home: ctx.home.as_deref(),
    };
    let found = resolve(&link.path, &roots, exists);
    Some(Hit {
        line: at.line,
        link,
        found,
    })
}

/// Runs an editor command.
pub trait Launch {
    fn run(&mut self, argv: &[String]) -> io::Result<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// A missing file: the click does nothing.
    Nothing,
    Opened,
    Failed,
}

/// Opens the file of `hit` with the `editor.command` template.
pub fn open(hit: &Hit, editor: &str, launch: &mut impl Launch) -> Click {
    let Found::At(path) = &hit.found else {
        return Click::Nothing;
    };
    let argv = aval_desktop_core::settings::editor_argv(editor, path, hit.link.line, hit.link.col);
    match launch.run(&argv) {
        Ok(()) => Click::Opened,
        Err(err) => {
            tracing::warn!("editor {argv:?} did not start: {err}");
            Click::Failed
        }
    }
}

/// Starts the editor as a child of the app, in the login environment.
pub struct Process {
    env: HashMap<String, String>,
}

impl Process {
    /// The login environment of the user, as soon as `warm` has read it; the
    /// app's own until then.
    pub fn new() -> Self {
        Process {
            env: LOGIN
                .get()
                .cloned()
                .unwrap_or_else(|| env::vars().collect()),
        }
    }
}

impl Default for Process {
    fn default() -> Self {
        Self::new()
    }
}

impl Launch for Process {
    fn run(&mut self, argv: &[String]) -> io::Result<()> {
        let (program, args) = argv
            .split_first()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        let mut child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.env)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        // Reaped off the UI thread, so the editor does not stay a zombie.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

static LOGIN: OnceLock<HashMap<String, String>> = OnceLock::new();

/// Reads the login environment once, off the UI thread.
pub fn warm() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    std::thread::spawn(|| {
        let shell = env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        if let Some(vars) = login_env(Path::new(&shell), Duration::from_secs(5)) {
            let _ = LOGIN.set(vars);
        }
    });
}

impl Ctx {
    /// For a terminal whose cwd is `cwd`: the root is its nearest `.git` ancestor.
    pub fn for_cwd(cwd: &str) -> Self {
        let root = Path::new(cwd)
            .ancestors()
            .find(|d| d.join(".git").exists())
            .map_or(cwd, |d| d.to_str().unwrap_or(cwd));
        Ctx {
            cwd: cwd.to_string(),
            root: root.to_string(),
            home: env::var("HOME").ok(),
        }
    }
}

/// `editor.command` as `desktop.toml` has it now; empty falls back to what
/// opens a file on this system.
pub fn editor_command() -> String {
    let set = config_path(|k| env::var(k).ok())
        .and_then(|p| Store::open(&p).ok())
        .map(|s| s.settings().editor.command.clone())
        .unwrap_or_default();
    if set.trim().is_empty() && !cfg!(target_os = "macos") {
        return "xdg-open {path}".into();
    }
    set
}

/// The file system, for `hit_at`.
pub fn is_file(path: &str) -> bool {
    Path::new(path).is_file()
}
