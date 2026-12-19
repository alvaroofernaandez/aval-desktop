//! `aval history <query> --json`: the past Claude Code conversations that
//! match a query (#41). `aval history` is outside core's protocol
//! (docs/core-contract.md section 11) and needs at least one query word;
//! replace this module when core has a history method.

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;

use crate::aval_version::capture;

const TIMEOUT: Duration = Duration::from_secs(20);

/// What the CLI prints when nothing matches: exit status 1 and no output.
const NO_MATCH: &str = "exit status: 1";

/// One conversation. Keys the desktop does not use (`score`, `resume`, any new one) are ignored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Found {
    pub id: String,
    /// The project folder name.
    pub project: String,
    /// The absolute folder the conversation ran in.
    pub cwd: String,
    /// RFC 3339.
    pub last: String,
    /// The first prompt, shortened.
    pub excerpt: String,
}

/// The JSON array `aval history --json` prints. An item with no id is dropped.
pub fn parse(text: &str) -> io::Result<Vec<Found>> {
    let all: Vec<Found> = serde_json::from_str(text).map_err(io::Error::other)?;
    Ok(all.into_iter().filter(|f| !f.id.is_empty()).collect())
}

/// Runs the search with `login` (the login environment); call it off the UI thread.
/// No match is an empty list, not an error.
pub fn read(aval: &Path, login: &HashMap<String, String>, query: &str) -> io::Result<Vec<Found>> {
    let args = ["history", query, "--json", "--limit", "200"];
    match capture(aval, login, &args, TIMEOUT) {
        Ok(text) => parse(&text),
        Err(e) if e.to_string().ends_with(NO_MATCH) => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}
