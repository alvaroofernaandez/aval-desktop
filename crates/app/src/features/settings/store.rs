//! Reads and writes `desktop.toml` (docs/build.md, Settings). The rules are
//! in `aval_desktop_core::settings`; this file only touches the disk.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use aval_desktop_core::inbox::Inbox;
use aval_desktop_core::settings::{FontSize, Loaded, Settings, State};
use aval_desktop_protocol::path::desktop_dir;

/// `${XDG_CONFIG_HOME:-~/.config}/aval/desktop.toml`; a relative
/// `XDG_CONFIG_HOME` is ignored, as the XDG spec says.
pub fn config_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let base = var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("aval/desktop.toml"))
}

#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    loaded: Loaded,
}

impl Store {
    pub fn open(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        Ok(Store {
            path: path.to_path_buf(),
            loaded: Loaded::from_text(text.as_deref()),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn settings(&self) -> &Settings {
        &self.loaded.settings
    }

    /// Why the file on disk was refused.
    pub fn invalid(&self) -> Option<&str> {
        self.loaded.invalid.as_deref()
    }

    /// Writes `settings` at once. `Ok(false)`: the file on disk is invalid
    /// and is never overwritten.
    pub fn save(&mut self, settings: Settings) -> io::Result<bool> {
        let Some(text) = self.loaded.render(&settings) else {
            return Ok(false);
        };
        write_atomic(&self.path, &text)?;
        self.loaded = Loaded::from_text(Some(&text));
        Ok(true)
    }
}

/// A temp file in the same folder, then a rename over `path`: a crash leaves
/// the old file or the new one, never half of one.
pub(crate) fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let tmp = dir.join(name);
    let result = fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// `<state>/aval/desktop/state.json`, beside `core.log`.
pub fn state_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    Some(desktop_dir(var)?.join("state.json"))
}

/// A missing or unreadable file gives the defaults.
pub fn load_state(path: &Path) -> State {
    State::from_json(fs::read_to_string(path).ok().as_deref())
}

/// On quit, and when `Debounce::due` says so.
pub fn save_state(path: &Path, state: &State) -> io::Result<()> {
    write_atomic(path, &state.to_json())
}

/// Replaces the inbox in the file and keeps the rest of the state. Meant for
/// the background executor: it reads, then writes atomically.
pub fn save_inbox(path: &Path, inbox: &Inbox) -> io::Result<()> {
    let mut state = load_state(path);
    state.inbox = inbox.clone();
    save_state(path, &state)
}

/// Replaces the panels' visibility in the file and keeps the rest of the
/// state. Meant for the background executor, like `save_inbox`.
pub fn save_chrome(path: &Path, chrome: aval_desktop_core::shell::Chrome) -> io::Result<()> {
    let mut state = load_state(path);
    state.chrome = chrome;
    save_state(path, &state)
}

/// Writes `terminal.font_size` and keeps the rest of the file (the zoom keys).
/// `Ok(false)`: the file on disk is invalid and is left alone.
pub fn save_font_size(path: &Path, size: FontSize) -> io::Result<bool> {
    let mut store = Store::open(path)?;
    let mut settings = store.settings().clone();
    settings.terminal.font_size = size;
    store.save(settings)
}
