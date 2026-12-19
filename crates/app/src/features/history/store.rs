//! `history.json`: the desktop's own records and its tombstones, read at start
//! and written after every change.

use std::fs;
use std::path::PathBuf;

use aval_desktop_core::agents::epoch;
use aval_desktop_core::history::{Record, Store};
use aval_desktop_protocol::history_cli::Found;

use crate::features::panels::store::state_path;
use crate::features::settings::store::write_atomic;

/// `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/history.json`.
pub fn history_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    state_path(var, "history.json")
}

/// What `aval history` found, as a record. It knows no title, answer or turn
/// count, so the first prompt stands in for the title.
pub fn record_from(found: Found) -> Record {
    Record {
        id: found.id,
        agent: "claude".into(),
        project: found.cwd,
        title: found.excerpt.clone(),
        prompt: found.excerpt,
        last: epoch(&found.last).map_or(0, |s| s as i64),
        ..Record::default()
    }
}

/// The store in memory and the file it is kept in.
pub struct Held {
    pub store: Store,
    path: Option<PathBuf>,
    /// The file on disk could not be read: it is never written over.
    invalid: bool,
}

impl Held {
    pub fn open(path: Option<PathBuf>) -> Self {
        let text = path.as_ref().and_then(|p| fs::read_to_string(p).ok());
        let loaded = Store::from_json(text.as_deref());
        if let Some(why) = &loaded.invalid {
            tracing::warn!("history.json is not read, and kept as it is: {why}");
        }
        Held {
            store: loaded.store,
            invalid: loaded.invalid.is_some(),
            path,
        }
    }

    /// Runs `change` on the store, then saves it.
    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Store) -> T) -> T {
        let out = change(&mut self.store);
        self.save();
        out
    }

    fn save(&self) {
        let Some(path) = self.path.as_ref().filter(|_| !self.invalid) else {
            return;
        };
        if let Err(err) = write_atomic(path, &self.store.to_json()) {
            tracing::warn!("history.json not written: {err}");
        }
    }
}
