//! What the picker asks core: `history.search`. The search is injected like the
//! hub reads, so tests never touch a socket.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use aval_desktop_core::agents::epoch;
use aval_desktop_core::history::Record;
use aval_desktop_core::hub::serves;
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::types::{HistoryRow, HistorySearch};

/// The most core gives in one answer; the picker draws it 50 at a time.
const LIMIT: u32 = 200;

/// One answer of core.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub rows: Vec<Record>,
    /// Core left rows out.
    pub more: bool,
    /// When the last row ran, as core wrote it: what asks for the next page.
    pub oldest: Option<String>,
}

/// `(query, before)` to the sessions; none when core does not serve `history.search`.
pub type Search = Arc<dyn Fn(&str, Option<&str>) -> Result<Option<Found>, String> + Send + Sync>;

/// A row as a record. Core knows no title, answer or turn count, so the first
/// prompt stands in for the title.
pub fn record_from(row: HistoryRow, matched: bool) -> Record {
    Record {
        id: row.id,
        agent: row.agent,
        project: row.cwd,
        title: row.excerpt.clone(),
        prompt: row.excerpt,
        last: epoch(&row.last).map_or(0, |s| s as i64),
        here: row.here,
        matched,
        ..Record::default()
    }
}

/// The real read: core at `socket`, for the window on `workspace`.
pub fn real(socket: Option<PathBuf>, workspace: &str) -> Search {
    // Core refuses a relative folder.
    let cwd = Path::new(workspace)
        .is_absolute()
        .then(|| workspace.to_string());
    Arc::new(move |query, before| {
        let sock = socket.as_deref().ok_or("no-socket")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        if !serves(&conn.hello().methods, "history.search") {
            return Ok(None);
        }
        let page = conn
            .call(&HistorySearch {
                query: query.to_string(),
                cwd: cwd.clone(),
                limit: Some(LIMIT),
                before: before.map(str::to_string),
            })
            .map_err(|e| e.to_string())?;
        Ok(Some(Found {
            more: page.more,
            oldest: page.rows.last().map(|r| r.last.clone()),
            rows: page
                .rows
                .into_iter()
                .map(|r| record_from(r, !query.is_empty()))
                .collect(),
        }))
    })
}
