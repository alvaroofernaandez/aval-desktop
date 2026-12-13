//! Where the update machine's first event comes from.

use std::process::Command;

use aval_desktop_core::update::{
    CHECK_TIMEOUT_SECS, Failure, Latest, failure_of_status, parse_latest, repo_slug,
};

/// Where releases are published and how long a check may take.
pub struct Feed {
    pub api: String,
    pub repo: String,
    pub timeout_secs: u64,
}

impl Feed {
    /// The GitHub releases of this repository (`repository` in Cargo.toml).
    pub fn github() -> Feed {
        Feed {
            api: "https://api.github.com".into(),
            repo: env!("CARGO_PKG_REPOSITORY").into(),
            timeout_secs: CHECK_TIMEOUT_SECS,
        }
    }
}

/// Asks the feed for the newest release. Blocks: call it off the UI thread.
pub fn fetch(feed: &Feed) -> Result<Latest, Failure> {
    let slug = repo_slug(&feed.repo).ok_or_else(|| Failure::Check("no repository".into()))?;
    let url = format!("{}/repos/{slug}/releases/latest", feed.api);
    let out = Command::new("curl")
        .args(["-sS", "--max-time", &feed.timeout_secs.to_string()])
        .args(["-H", "Accept: application/vnd.github+json"])
        .args(["-H", "User-Agent: aval-desktop"])
        .args(["-w", "\n%{http_code}", &url])
        .output()
        .map_err(|_| Failure::Check("curl".into()))?;
    if !out.status.success() {
        return Err(curl_failure(out.status.code()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, status) = text.rsplit_once('\n').unwrap_or(("", "0"));
    match status.trim().parse::<u16>() {
        Ok(200) => parse_latest(body),
        Ok(other) => Err(failure_of_status(other)),
        Err(_) => Err(Failure::Check("bad reply".into())),
    }
}

/// The stub the frame calls until the live check is wired.
pub fn check(current: &str) -> Result<String, Failure> {
    Ok(current.to_string())
}

/// What a curl exit code says about the network.
pub(super) fn curl_failure(code: Option<i32>) -> Failure {
    match code {
        // Could not resolve the host, or connect.
        Some(6 | 7) => Failure::Offline,
        Some(28) => Failure::Check("timeout".into()),
        // `-f`: the server answered with an error status.
        Some(22) => Failure::Check("HTTP error".into()),
        other => Failure::Check(format!("curl {}", other.unwrap_or(-1))),
    }
}
