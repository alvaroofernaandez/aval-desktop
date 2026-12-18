//! Quiet hours from aval's `notify.toml` read from disk (docs/core-contract.md
//! section 11, gap G11), kept for a core without `notify.get`, and the
//! `notify.get` / `notify.set` calls (aval#417).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::types::Request;

/// The `[dnd]` table: local times as "HH:MM", the range may cross midnight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dnd {
    pub start: String,
    pub end: String,
}

/// `<config home>/aval/notify.toml`, next to aval's `config`.
pub fn notify_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let home = var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(home.join("aval/notify.toml"))
}

/// `None` for an invalid file, or one without both keys as strings.
pub fn parse_dnd(text: &str) -> Option<Dnd> {
    let table: toml::Table = text.parse().ok()?;
    let dnd = table.get("dnd")?.as_table()?;
    let text = |key: &str| dnd.get(key)?.as_str().map(str::to_owned);
    Some(Dnd {
        start: text("start")?,
        end: text("end")?,
    })
}

/// Reads the file at `path`; any failure is `None`.
pub fn read_dnd(path: &Path) -> Option<Dnd> {
    parse_dnd(&std::fs::read_to_string(path).ok()?)
}

/// `[sound]` of notify.toml.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sound {
    pub enabled: bool,
    pub blocked: String,
    pub done: String,
}

/// What `notify.get` returns and `notify.set` takes (a full replace); core
/// ignores `path` on the way in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifySettings {
    pub sound: Sound,
    pub dnd: Option<Dnd>,
    #[serde(default)]
    pub path: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct NotifyGet {}
impl Request for NotifyGet {
    const METHOD: &'static str = "notify.get";
    type Response = NotifySettings;
}

#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct NotifySet(pub NotifySettings);
impl Request for NotifySet {
    const METHOD: &'static str = "notify.set";
    type Response = NotifySettings;
}
