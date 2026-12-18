//! The runs reader and the plan watcher (docs/core-contract.md section 11).
//! Temporary: replaced by the G9 read method (aval#416) when it lands.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::Request;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunState {
    Preparing,
    Running,
    Waiting,
    Blocked,
    Done,
    Stopped,
    /// A state a newer core adds.
    #[default]
    #[serde(other)]
    Unknown,
}

/// A run file: `{id, file, item, path, branch, terminal, state, started}`.
/// `started` is kept as the JSON it came as (its type is unverified).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Run {
    pub id: String,
    pub file: String,
    pub item: String,
    pub path: String,
    pub branch: String,
    pub terminal: String,
    pub state: RunState,
    pub started: Value,
    /// Only core knows it; a run file does not carry it.
    #[serde(default)]
    pub tests: Option<RunTests>,
}

impl From<RunInfo> for Run {
    fn from(r: RunInfo) -> Run {
        Run {
            id: r.id,
            file: r.file,
            item: r.item,
            path: r.path,
            branch: r.branch,
            terminal: r.terminal,
            state: r.state,
            started: r.started,
            tests: r.tests,
        }
    }
}

/// A run as `runs.ls` and `run.changed` carry it (aval docs/core-protocol.md).
/// `started` is kept as the JSON it came as.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RunInfo {
    pub id: String,
    pub file: String,
    pub item: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub commit: Option<String>,
    pub path: String,
    pub branch: String,
    pub terminal: String,
    pub state: RunState,
    pub started: Value,
    #[serde(default)]
    pub tests: Option<RunTests>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct RunTests {
    pub passed: u32,
    pub total: u32,
}

/// The run store, oldest first. `run.changed` is not replayed: call it after
/// `subscribe`.
#[derive(Clone, Debug, Serialize)]
pub struct RunsLs {}
impl Request for RunsLs {
    const METHOD: &'static str = "runs.ls";
    type Response = Vec<RunInfo>;
}

/// A plan file of `odd/tasks`; `text` is `None` when it cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanEntry {
    pub path: PathBuf,
    /// Seconds since the epoch.
    pub modified: u64,
    pub text: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub hash: String,
    pub subject: String,
}

pub fn parse_run(text: &str) -> Result<Run, serde_json::Error> {
    serde_json::from_str(text)
}

/// The run files of `dir` by id; a file that is unreadable or not a run is
/// skipped, a missing directory is no runs.
pub fn read_runs(dir: &Path) -> Vec<Run> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut runs: Vec<Run> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| parse_run(&fs::read_to_string(p).ok()?).ok())
        .collect();
    runs.sort_by(|a, b| a.id.cmp(&b.id));
    runs
}

fn seconds(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// The `*.md` files of `<repo>/odd/tasks`, by path.
pub fn plan_files(repo: &Path) -> Vec<PlanEntry> {
    let Ok(entries) = fs::read_dir(repo.join("odd/tasks")) else {
        return Vec::new();
    };
    let mut files: Vec<PlanEntry> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .map(|path| PlanEntry {
            modified: fs::metadata(&path).map_or(0, |m| seconds(&m)),
            text: fs::read_to_string(&path).ok(),
            path,
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

/// What a look at the plan file and the run files saw: path, modified time
/// and size of each.
fn stamp(plan: &Path, runs: &Path) -> Vec<(PathBuf, Option<SystemTime>, u64)> {
    let mut paths = vec![plan.to_path_buf()];
    if let Ok(entries) = fs::read_dir(runs) {
        paths.extend(entries.flatten().map(|e| e.path()));
    }
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let meta = fs::metadata(&p).ok();
            let at = meta.as_ref().and_then(|m| m.modified().ok());
            (p, at, meta.map_or(0, |m| m.len()))
        })
        .collect()
}

/// Calls `on_change` from its own thread when the plan file or a run file
/// changes (looked at every `every`); dropping it stops the thread.
pub struct Follow {
    stop: Arc<AtomicBool>,
}

impl Drop for Follow {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn follow(
    plan: &Path,
    runs: &Path,
    every: Duration,
    on_change: impl Fn() + Send + 'static,
) -> Follow {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let (plan, runs) = (plan.to_path_buf(), runs.to_path_buf());
    thread::spawn(move || {
        let mut seen = stamp(&plan, &runs);
        while !flag.load(Ordering::Relaxed) {
            thread::sleep(every);
            let now = stamp(&plan, &runs);
            if now != seen {
                seen = now;
                on_change();
            }
        }
    });
    Follow { stop }
}

/// The last `count` commits of `branch`, newest first; empty when the branch
/// or the repository does not exist.
pub fn git_log(repo: &Path, branch: &str, count: usize) -> Vec<LogEntry> {
    if branch.is_empty() || branch.starts_with('-') {
        return Vec::new();
    }
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "log",
            "--format=%h%x09%s",
            "-n",
            &count.to_string(),
            branch,
            "--",
        ])
        .output();
    let out = match out {
        Ok(o) if o.status.success() => o,
        _ => return Vec::new(),
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(hash, subject)| LogEntry {
            hash: hash.to_string(),
            subject: subject.to_string(),
        })
        .collect()
}

/// The branch checked out in `repo`.
pub fn git_branch(repo: &Path) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!name.is_empty()).then_some(name)
}
