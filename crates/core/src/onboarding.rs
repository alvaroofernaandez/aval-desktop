//! The first-run welcome (#24): the rules without a window or a socket.

use std::collections::BTreeSet;
use std::path::Path;

pub const MAX_PROJECTS: usize = 8;

/// The oldest `aval` this app works with.
pub const MIN_VERSION: Semver = Semver {
    major: 0,
    minor: 6,
    patch: 0,
};

/// A `hello` round trip under this many ms reads as "Al instante".
pub const INSTANT_MS: u64 = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Semver {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    Current,
    Dev,
    Old(Semver),
}

impl Version {
    /// A dev build has no number to compare and counts as up to date.
    pub fn is_ok(self) -> bool {
        !matches!(self, Version::Old(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Homebrew,
    Path,
    Chosen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Responds {
    Instant,
    Ms(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub path: String,
    pub days: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// No `aval` on the `PATH` or at `core.aval_path`.
    NotFound,
    /// `aval version` is below `MIN_VERSION`, or `hello` said `version`.
    TooOld,
    /// `aval version` did not run or did not end well.
    Unreadable,
    /// `hello` was refused for another reason.
    Refused,
    /// Nothing answered on the socket.
    Unreachable,
}

/// What a passing row shows beside its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Installed {
        source: Source,
        path: String,
    },
    /// The number, or "dev" for a build without one.
    Version(String),
    Yes,
    Responds(Responds),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CheckState {
    #[default]
    Pending,
    Ok(Value),
    Fail(Failure),
    /// An earlier row failed, so this one was not tried.
    Skipped,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Check {
    pub rows: [CheckState; 4],
}

impl Check {
    /// Every row passed: the line "Conectado a aval." shows.
    pub fn connected(&self) -> bool {
        self.rows.iter().all(|r| matches!(r, CheckState::Ok(_)))
    }
}

/// The first `x.y.z` in `text`, with or without a leading `v`.
pub fn parse_semver(text: &str) -> Option<Semver> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find_map(|token| {
            let mut parts = token.split('.');
            let mut next = || parts.next()?.parse::<u32>().ok();
            let (major, minor, patch) = (next()?, next()?, next()?);
            parts.next().is_none().then_some(Semver {
                major,
                minor,
                patch,
            })
        })
}

pub fn version_check(text: &str) -> Version {
    match parse_semver(text) {
        None => Version::Dev,
        Some(v) if v >= MIN_VERSION => Version::Current,
        Some(v) => Version::Old(v),
    }
}

/// Where `found` came from: a path the person chose, Homebrew, or the `PATH`.
pub fn source(found: &Path, pinned: bool) -> Source {
    if pinned {
        Source::Chosen
    } else if found.starts_with("/opt/homebrew") || found.starts_with("/home/linuxbrew") {
        Source::Homebrew
    } else {
        Source::Path
    }
}

pub fn responds(ms: u64) -> Responds {
    if ms < INSTANT_MS {
        Responds::Instant
    } else {
        Responds::Ms(ms)
    }
}

/// Days with at least one commit, from the `YYYY-MM-DD` of each commit.
pub fn commit_days(dates: &[&str]) -> u8 {
    let days: BTreeSet<&str> = dates.iter().copied().collect();
    u8::try_from(days.len()).unwrap_or(u8::MAX)
}

/// Most active first, then by name, at most `MAX_PROJECTS`.
pub fn rank(mut projects: Vec<Project>) -> Vec<Project> {
    projects.sort_by(|a, b| b.days.cmp(&a.days).then_with(|| a.name.cmp(&b.name)));
    projects.truncate(MAX_PROJECTS);
    projects
}
