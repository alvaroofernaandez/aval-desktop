//! The first-run welcome (#24): the rules without a window or a socket.

use std::collections::BTreeSet;
use std::path::Path;

use crate::settings::{KeyStyle, Settings, Theme};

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
    /// The last 7 days, the last being today: where a commit landed.
    pub dots: [bool; 7],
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

/// What the line under the rows says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Nothing came back yet: "Buscando aval…".
    Searching,
    /// Some rows passed, others are on their way: "Comprobando aval…".
    Checking,
    /// All four passed: "Conectado a aval.".
    Connected,
    /// A row failed: the failing row speaks and the buttons offer a way out.
    Failed,
}

impl Check {
    pub fn status(&self) -> Status {
        let any = |f: fn(&CheckState) -> bool| self.rows.iter().any(f);
        if any(|r| matches!(r, CheckState::Fail(_))) {
            Status::Failed
        } else if self.connected() {
            Status::Connected
        } else if any(|r| matches!(r, CheckState::Ok(_))) {
            Status::Checking
        } else {
            Status::Searching
        }
    }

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

/// Whether `v`, as printed in `text`, carries a pre-release tag (`0.7.0-rc.1`).
fn is_prerelease(text: &str, v: Semver) -> bool {
    let printed = format!("{}.{}.{}", v.major, v.minor, v.patch);
    text.find(&printed)
        .and_then(|at| text[at + printed.len()..].strip_prefix('-'))
        .is_some_and(|tag| tag.starts_with(|c: char| c.is_ascii_alphabetic()))
}

/// A build without a number is a dev build. A pre-release of the minimum
/// comes before the minimum, as semver orders it.
pub fn version_check(text: &str) -> Version {
    match parse_semver(text) {
        None => Version::Dev,
        Some(v) if v > MIN_VERSION || (v == MIN_VERSION && !is_prerelease(text, v)) => {
            Version::Current
        }
        Some(v) => Version::Old(v),
    }
}

/// Where `found` came from: a path the person chose, Homebrew, or the `PATH`.
pub fn source(found: &Path, pinned: bool) -> Source {
    if pinned {
        Source::Chosen
    } else if found.starts_with("/opt/homebrew") {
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Connect,
    Theme,
    Space,
}

impl Step {
    pub fn number(self) -> u8 {
        match self {
            Step::Connect => 1,
            Step::Theme => 2,
            Step::Space => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advance {
    Moved,
    Finished,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flow {
    pub step: Step,
}

impl Flow {
    /// Moves on; on the last step it is the end ("Abrir espacio").
    pub fn advance(&mut self) -> Advance {
        self.step = match self.step {
            Step::Connect => Step::Theme,
            Step::Theme => Step::Space,
            Step::Space => return Advance::Finished,
        };
        Advance::Moved
    }

    pub fn back(&mut self) {
        self.step = match self.step {
            Step::Space => Step::Theme,
            _ => Step::Connect,
        };
    }

    /// "Continuar" waits for the checks to end, pass or fail: a failure never
    /// blocks it, so setup can finish offline.
    pub fn can_continue(&self, checks_done: bool) -> bool {
        self.step != Step::Connect || checks_done
    }
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date.
fn day_number(date: &str) -> Option<i64> {
    let mut parts = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// The last 7 days, the last one being `today`: true where a commit landed.
pub fn week_dots(today: &str, dates: &[&str]) -> [bool; 7] {
    let mut dots = [false; 7];
    let Some(today) = day_number(today) else {
        return dots;
    };
    for date in dates {
        if let Some(back) = day_number(date).map(|d| today - d)
            && (0..7).contains(&back)
        {
            dots[(6 - back) as usize] = true;
        }
    }
    dots
}

/// The welcome shows on the first launch, until it is finished or skipped.
pub fn first_run(settings: &Settings) -> bool {
    !settings.onboarding.seen
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    Step,
    /// The end: open this project as the first space, or none.
    Open(Option<Project>),
}

/// What the welcome shows and has chosen so far.
#[derive(Clone, Debug)]
pub struct Setup {
    pub flow: Flow,
    pub check: Check,
    /// The checks are running.
    pub checking: bool,
    pub projects: Vec<Project>,
    pub folder: usize,
    pub theme: Theme,
    pub keys: KeyStyle,
    /// The animated intro is on screen, before step 1.
    pub intro: bool,
}

impl Setup {
    /// A welcome whose checks are about to run.
    pub fn new(theme: Theme, keys: KeyStyle) -> Self {
        Setup {
            flow: Flow::default(),
            check: Check::default(),
            checking: true,
            projects: Vec::new(),
            folder: 0,
            theme,
            keys,
            intro: false,
        }
    }

    /// Starts on the intro (when motion allows it) instead of step 1.
    pub fn with_intro(mut self, intro: bool) -> Self {
        self.intro = intro;
        self
    }

    pub fn end_intro(&mut self) {
        self.intro = false;
    }

    pub fn can_continue(&self) -> bool {
        self.flow.can_continue(!self.checking)
    }

    pub fn finish_checks(&mut self, check: Check) {
        self.check = check;
        self.checking = false;
    }

    /// "Reintentar" and a new `aval` path: all rows wait again.
    pub fn retry(&mut self) {
        self.check = Check::default();
        self.checking = true;
    }

    pub fn set_projects(&mut self, projects: Vec<Project>) {
        self.projects = projects;
        self.folder = 0;
    }

    pub fn pick_folder(&mut self, index: usize) {
        if index < self.projects.len() {
            self.folder = index;
        }
    }

    pub fn on_continue(&mut self) -> Next {
        match self.flow.advance() {
            Advance::Moved => Next::Step,
            Advance::Finished => Next::Open(self.projects.get(self.folder).cloned()),
        }
    }
}
