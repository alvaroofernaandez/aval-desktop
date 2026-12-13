//! Quiet hours from aval's `notify.toml` (docs/core-contract.md section 11,
//! gap G11). Read-only. Replace this module when notification settings reach
//! the protocol (alvaroofernaandez/aval#417).

use std::path::{Path, PathBuf};

/// The `[dnd]` table: local times as "HH:MM", the range may cross midnight.
#[derive(Clone, Debug, PartialEq, Eq)]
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
