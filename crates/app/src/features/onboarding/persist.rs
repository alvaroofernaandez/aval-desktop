//! What the welcome writes to `desktop.toml`: the theme, the key style, the
//! `aval` path and `onboarding.seen`. Each write is read-change-save.

use std::io;
use std::path::Path;

use aval_desktop_core::settings::{KeyStyle, Settings, Theme};

use crate::features::settings::store::Store;

/// Applies `change` to the file's settings and saves. `Ok(None)`: the file is
/// invalid and was left alone.
pub fn update(path: &Path, change: impl FnOnce(&mut Settings)) -> io::Result<Option<Settings>> {
    let mut store = Store::open(path)?;
    let mut settings = store.settings().clone();
    change(&mut settings);
    Ok(store.save(settings.clone())?.then_some(settings))
}

pub fn set_theme(path: &Path, theme: Theme) -> io::Result<Option<Settings>> {
    update(path, |s| s.appearance.theme = theme)
}

pub fn set_keys(path: &Path, style: KeyStyle) -> io::Result<Option<Settings>> {
    update(path, |s| s.keys.style = style)
}

pub fn set_aval_path(path: &Path, aval: &Path) -> io::Result<Option<Settings>> {
    update(path, |s| s.core.aval_path = aval.display().to_string())
}

/// Finished or skipped: the welcome does not show again.
pub fn mark_seen(path: &Path) -> io::Result<Option<Settings>> {
    update(path, |s| s.onboarding.seen = true)
}
