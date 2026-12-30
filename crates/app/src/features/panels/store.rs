//! `pins.json`: read at start, written after every change.

use std::fs;
use std::path::PathBuf;

use aval_desktop_core::panels::{Pin, PinKind, Pins};

use crate::features::settings::store::write_atomic;

/// `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/pins.json`.
pub fn pins_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    state_path(var, "pins.json")
}

/// `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/<file>`.
pub fn state_path(var: impl Fn(&str) -> Option<String>, file: &str) -> Option<PathBuf> {
    let base = var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(base.join("aval/desktop").join(file))
}

/// The pins in memory and the file they are kept in.
pub struct Held {
    pins: Pins,
    path: Option<PathBuf>,
    /// The file on disk could not be read as pins: it is never written over.
    invalid: bool,
}

impl Held {
    pub fn open(path: Option<PathBuf>) -> Self {
        let text = path.as_ref().and_then(|p| fs::read_to_string(p).ok());
        let loaded = Pins::from_json(text.as_deref());
        if let Some(why) = &loaded.invalid {
            tracing::warn!("pins.json is not read, and kept as it is: {why}");
        }
        Held {
            pins: loaded.pins,
            invalid: loaded.invalid.is_some(),
            path,
        }
    }

    pub fn add(&mut self, root: &str, pin: Pin) -> bool {
        let added = self.pins.add(root, pin);
        if added {
            self.save();
        }
        added
    }

    pub fn remove(&mut self, root: &str, kind: PinKind, label: &str) -> bool {
        let removed = self.pins.remove(root, kind, label);
        if removed {
            self.save();
        }
        removed
    }

    pub fn list(&self, root: &str) -> &[Pin] {
        self.pins.list(root)
    }

    fn save(&self) {
        let Some(path) = self.path.as_ref().filter(|_| !self.invalid) else {
            return;
        };
        if let Err(err) = write_atomic(path, &self.pins.to_json()) {
            tracing::warn!("pins.json not written: {err}");
        }
    }
}
