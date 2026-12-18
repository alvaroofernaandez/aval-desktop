//! Reads the plan of a folder: its files, the runs and the branch's commits.
//! Blocking (files and `git`): call it on a background executor.

use std::path::{Path, PathBuf};

use aval_desktop_core::plan::{
    Commit, Model, PlanFile, Run, RunState, Tests, names, parse, pick_file,
};
use aval_desktop_protocol::runs;

/// How many commits are read from the branch.
const LOG: usize = 30;

/// What the view shows for a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    Plan(Model),
    /// The file has no items.
    Empty,
    Unreadable,
    /// The folder has no `odd/tasks` plan.
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    pub shown: Shown,
    /// The plan files by name, and which one is shown.
    pub files: Vec<String>,
    pub picked: Option<usize>,
}

/// The folder at or above `cwd` that holds `odd/tasks`.
pub fn find_root(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors()
        .find(|dir| dir.join("odd/tasks").is_dir())
        .map(Path::to_path_buf)
}

fn state(state: runs::RunState) -> RunState {
    match state {
        runs::RunState::Preparing => RunState::Preparing,
        runs::RunState::Running => RunState::Running,
        runs::RunState::Waiting => RunState::Waiting,
        runs::RunState::Blocked => RunState::Blocked,
        runs::RunState::Done | runs::RunState::Unknown => RunState::Done,
        runs::RunState::Stopped => RunState::Stopped,
    }
}

/// Loads the plan of `root`; `pick` is the index of the file the person chose,
/// else the file choice of `core::plan` (the newest file when none qualifies).
pub fn load(root: &Path, runs_dir: &Path, pick: Option<usize>) -> Loaded {
    load_runs(root, runs::read_runs(runs_dir), pick)
}

/// `load` over runs already read: the run files, or core's `runs.ls`.
pub fn load_runs(root: &Path, all: Vec<runs::Run>, pick: Option<usize>) -> Loaded {
    let entries = runs::plan_files(root);
    let files: Vec<String> = entries
        .iter()
        .map(|e| {
            e.path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into()
        })
        .collect();
    let core_runs: Vec<Run> = all
        .iter()
        .map(|r| Run {
            file: r.file.clone(),
            item: r.item.clone(),
            state: state(r.state),
            branch: r.branch.clone(),
            tests: r.tests.map(|t| Tests {
                passed: t.passed,
                total: t.total,
            }),
        })
        .collect();
    let listed: Vec<PlanFile> = entries
        .iter()
        .map(|e| PlanFile {
            path: e.path.to_string_lossy().into(),
            modified: e.modified,
            unchecked: e
                .text
                .as_deref()
                .is_some_and(|t| parse(t).iter().any(|i| !i.done)),
        })
        .collect();
    let newest = (0..entries.len()).max_by_key(|&i| (entries[i].modified, std::cmp::Reverse(i)));
    let picked = pick
        .filter(|&i| i < entries.len())
        .or_else(|| pick_file(&listed, &core_runs))
        .or(newest);
    let shown = match picked {
        None => Shown::None,
        Some(i) => show(root, &entries[i], &files[i], &all, &core_runs),
    };
    Loaded {
        shown,
        files,
        picked,
    }
}

fn show(
    root: &Path,
    entry: &runs::PlanEntry,
    name: &str,
    all: &[runs::Run],
    core_runs: &[Run],
) -> Shown {
    let Some(text) = &entry.text else {
        return Shown::Unreadable;
    };
    if parse(text).is_empty() {
        return Shown::Empty;
    }
    let path = entry.path.to_string_lossy();
    let mine: Vec<usize> = (0..all.len())
        .filter(|&i| names(&all[i].file, &path))
        .collect();
    let latest = mine.last().map(|&i| &all[i]);
    let repo = latest.map_or(root, |r| Path::new(&r.path));
    let branch = latest
        .map(|r| r.branch.clone())
        .or_else(|| runs::git_branch(repo))
        .unwrap_or_else(|| "HEAD".into());
    let log: Vec<Commit> = runs::git_log(repo, &branch, LOG)
        .into_iter()
        .map(|c| Commit {
            hash: c.hash,
            subject: c.subject,
        })
        .collect();
    let mine_runs: Vec<Run> = mine.iter().map(|&i| core_runs[i].clone()).collect();
    Shown::Plan(Model::new(name, text, &mine_runs, &log, &branch))
}
