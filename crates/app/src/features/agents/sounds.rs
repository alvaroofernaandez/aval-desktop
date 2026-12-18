//! The sound switch of core's `notify.toml`, which sits next to `desktop.toml`,
//! read from disk: the agents footer and the Settings row of a core without
//! `notify.get`. With one, Settings asks core (`settings::sounds`).

use std::path::PathBuf;

use aval_desktop_core::agents::sounds_on;

/// `${XDG_CONFIG_HOME:-~/.config}/aval/notify.toml`; a relative
/// `XDG_CONFIG_HOME` is ignored, as the XDG spec says.
pub fn notify_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let base = var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("aval/notify.toml"))
}

/// Whether the sounds are on; a missing file is the default, off.
pub fn on_disk() -> bool {
    notify_path(|name| std::env::var(name).ok())
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|text| sounds_on(&text))
}
