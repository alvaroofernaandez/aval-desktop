//! Update check and install as a state machine (#37). Pure: the caller does
//! the network, the download and the install, and feeds the results in.

/// A cached check is good for this long (hypothesis, owner settles it).
pub const CACHE_SECS: u64 = 6 * 60 * 60;

/// A check that takes longer than this is a failure.
pub const CHECK_TIMEOUT_SECS: u64 = 15;

/// `major.minor.patch`, with an optional leading `v`.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// True when `latest` is a greater version than `current`. An unreadable
/// version is never newer.
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// A check is due when none ran yet or the last one is older than the cache.
pub fn check_due(now: u64, last_check: Option<u64>) -> bool {
    last_check.is_none_or(|last| now.saturating_sub(last) >= CACHE_SECS)
}

/// Why an update step failed; each has its card on the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Offline,
    RateLimited,
    Translocated,
    CannotReplace,
    ChecksumMismatch,
    Check(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    Idle,
    Available(String),
    Downloading { version: String, percent: u8 },
    Ready(String),
    Failed(Failure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The latest published version, or why the check failed.
    Checked(Result<String, Failure>),
    Start,
    Progress(u8),
    /// The archive's SHA-256 (hex) and the text of `SHA256SUMS`.
    Downloaded {
        asset: String,
        sha256: String,
        sums: String,
    },
    Installed,
    Failed(Failure),
}

/// What the app knows besides the machine.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub current: &'a str,
    pub skipped: Option<&'a str>,
}

impl Update {
    /// An event that does not fit the state is ignored, so a late or stray
    /// event cannot skip a step (a failed update stays failed).
    pub fn step(self, event: Event, ctx: &Context) -> Update {
        match (self, event) {
            (Update::Idle, Event::Checked(Ok(latest))) => {
                let skipped = ctx.skipped == Some(latest.as_str());
                if is_newer(ctx.current, &latest) && !skipped {
                    Update::Available(latest)
                } else {
                    Update::Idle
                }
            }
            (_, Event::Checked(Err(why))) | (_, Event::Failed(why)) => Update::Failed(why),
            (Update::Available(version), Event::Start) => Update::Downloading {
                version,
                percent: 0,
            },
            (Update::Downloading { version, .. }, Event::Progress(p)) => Update::Downloading {
                version,
                percent: p.min(100),
            },
            (
                Update::Downloading { version, .. },
                Event::Downloaded {
                    asset,
                    sha256,
                    sums,
                },
            ) => {
                if verify(&asset, &sha256, &sums) {
                    Update::Downloading {
                        version,
                        percent: 100,
                    }
                } else {
                    Update::Failed(Failure::ChecksumMismatch)
                }
            }
            (
                Update::Downloading {
                    version,
                    percent: 100,
                },
                Event::Installed,
            ) => Update::Ready(version),
            (state, _) => state,
        }
    }

    /// The label of the title-bar pill; none when there is no pill.
    pub fn pill(&self) -> Option<Pill> {
        let (label_key, version, percent) = match self {
            Update::Available(v) => ("update.pill.available", v, None),
            Update::Downloading { version, percent } => {
                ("update.pill.updating", version, Some(*percent))
            }
            Update::Ready(v) => ("update.pill.restart", v, None),
            Update::Idle | Update::Failed(_) => return None,
        };
        Some(Pill {
            label_key,
            version: version.clone(),
            percent,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pill {
    pub label_key: &'static str,
    pub version: String,
    pub percent: Option<u8>,
}

/// Checks `sha256` against the line of `sums` that names `asset`.
pub fn verify(asset: &str, sha256: &str, sums: &str) -> bool {
    sums.lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .any(|(hash, name)| {
            name.trim().trim_start_matches('*') == asset && hash.eq_ignore_ascii_case(sha256)
        })
}
