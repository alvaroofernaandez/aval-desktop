//! The `gh` CLI the app runs in the repository root. A trait, so tests play a
//! fake `gh` and never spawn the real binary.

use std::io::ErrorKind;
use std::process::Command;

use aval_desktop_core::i18n::t;
use aval_desktop_core::kanban::{Issue, MovePlan, Pr, parse_issues, parse_prs};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhError {
    /// `gh` is not installed.
    Missing,
    /// `gh` ran and failed: its first error line.
    Failed(String),
}

pub trait Gh: Send + Sync {
    /// Runs `gh args` in `cwd` and returns its output.
    fn run(&self, cwd: &str, args: &[&str]) -> Result<String, GhError>;
}

/// The real `gh`.
pub struct Cli;

impl Gh for Cli {
    fn run(&self, cwd: &str, args: &[&str]) -> Result<String, GhError> {
        let out = Command::new("gh")
            .args(args)
            .current_dir(cwd)
            .output()
            .map_err(|err| match err.kind() {
                ErrorKind::NotFound => GhError::Missing,
                _ => GhError::Failed(err.to_string()),
            })?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        let line = stderr.lines().find(|l| !l.trim().is_empty());
        Err(GhError::Failed(line.map_or_else(
            || t("kanban.gh.silent"),
            |l| l.trim().to_string(),
        )))
    }
}

/// What `gh` knows of the repository.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fetched {
    pub issues: Vec<Issue>,
    pub prs: Vec<Pr>,
}

/// The issues (open and closed, the last 100) and the pull requests of the
/// repository at `cwd`.
pub fn read(gh: &dyn Gh, cwd: &str) -> Result<Fetched, GhError> {
    let issues = gh.run(
        cwd,
        &[
            "issue",
            "list",
            "--state",
            "all",
            "--limit",
            "100",
            "--json",
            "number,title,labels,state,closedByPullRequestsReferences",
        ],
    )?;
    let prs = gh.run(
        cwd,
        &[
            "pr",
            "list",
            "--state",
            "all",
            "--limit",
            "100",
            "--json",
            "number,headRefName,state,statusCheckRollup",
        ],
    )?;
    Ok(Fetched {
        issues: parse_issues(&issues).map_err(GhError::Failed)?,
        prs: parse_prs(&prs).map_err(GhError::Failed)?,
    })
}

/// Writes a move: each `gh` call of the plan, stopping at the first that
/// fails. Nothing else touches GitHub.
pub fn write(gh: &dyn Gh, cwd: &str, plan: &MovePlan) -> Result<(), GhError> {
    for call in plan.gh_calls() {
        let args: Vec<&str> = call.iter().map(String::as_str).collect();
        gh.run(cwd, &args)?;
    }
    Ok(())
}
