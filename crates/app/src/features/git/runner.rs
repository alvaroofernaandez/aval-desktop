//! Runs `git` in a repository (D11: the app does, not core). Blocking: call
//! it on the background executor. Never pushes, forces or discards.

use std::process::{Command, Stdio};

use aval_desktop_core::git::{
    Branch, Entry, Sections, Status, Totals, parse_branches, parse_log, parse_numstat,
    parse_status, preview_totals, sections,
};

/// What one look at the repository found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub status: Status,
    pub sections: Sections,
    pub branches: Vec<Branch>,
    pub history: Vec<Entry>,
}

/// Reads branch, files and counts of the repository at `cwd`. The error is
/// git's own message (a folder that is no repository, for one).
pub fn read(cwd: &str) -> Result<Snapshot, String> {
    let status = parse_status(&run(cwd, &["status", "--porcelain=v2", "--branch", "-z"])?);
    let unstaged = parse_numstat(&run(cwd, &["diff", "--numstat", "-z"])?);
    let staged = parse_numstat(&run(cwd, &["diff", "--cached", "--numstat", "-z"])?);
    let sections = sections(&status, &staged, &unstaged);
    Ok(Snapshot {
        status,
        sections,
        branches: branches(cwd)?,
        history: history(cwd)?,
    })
}

fn git(cwd: &str, args: &[&str]) -> Command {
    let mut git = Command::new("git");
    git.arg("-C").arg(cwd).args(args).env("LC_ALL", "C");
    git.stdin(Stdio::null());
    git
}

/// Git's stdout, or its last stderr line when it fails. `LC_ALL=C` keeps the
/// message and the output format the same on every machine.
fn run(cwd: &str, args: &[&str]) -> Result<String, String> {
    let out = git(cwd, args).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.trim().to_string())
}

/// `git add -- <path>`.
pub fn stage(cwd: &str, path: &str) -> Result<(), String> {
    run(cwd, &["add", "--", path]).map(drop)
}

/// `git restore --staged -- <path>`; before the first commit there is no
/// HEAD to restore from, so the entry leaves the index with `rm --cached`.
pub fn unstage(cwd: &str, path: &str) -> Result<(), String> {
    if run(cwd, &["rev-parse", "--verify", "-q", "HEAD"]).is_err() {
        return run(cwd, &["rm", "--cached", "-q", "--", path]).map(drop);
    }
    run(cwd, &["restore", "--staged", "--", path]).map(drop)
}

/// The totals of what `git commit` would take: `git diff --cached --numstat`.
pub fn preview(cwd: &str) -> Result<Totals, String> {
    run(cwd, &["diff", "--cached", "--numstat", "-z"]).map(|out| preview_totals(&out))
}

/// `git commit -m <message>`, hooks included. The short hash, or everything
/// git (and a hook) printed.
pub fn commit(cwd: &str, message: &str) -> Result<String, String> {
    let out = git(cwd, &["commit", "-m", message])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let both = [&out.stdout, &out.stderr].map(|b| String::from_utf8_lossy(b).into_owned());
        return Err(both.join("\n"));
    }
    run(cwd, &["rev-parse", "--short", "HEAD"]).map(|hash| hash.trim().to_string())
}

pub fn branches(cwd: &str) -> Result<Vec<Branch>, String> {
    run(cwd, &["branch", "--list"]).map(|out| parse_branches(&out))
}

/// The last 50 commits. A repository with none has no HEAD yet: that is an
/// empty history, not an error.
pub fn history(cwd: &str) -> Result<Vec<Entry>, String> {
    if run(cwd, &["rev-parse", "--verify", "-q", "HEAD"]).is_err() {
        return Ok(Vec::new());
    }
    run(cwd, &["log", "-n", "50", "--format=%H%x1f%an%x1f%at%x1f%s"]).map(|out| parse_log(&out))
}

/// `git switch <name>`; git refuses on its own when files would be lost.
pub fn switch(cwd: &str, name: &str) -> Result<(), String> {
    run(cwd, &["switch", name]).map(drop)
}
