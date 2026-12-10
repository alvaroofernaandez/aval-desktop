//! What a keystroke does: runs an action, moves the leader island, or goes on
//! to the terminal. The window forwards each key here before the terminal.

use std::path::Path;

use aval_desktop_core::keys::{
    Chord, Context, Entry, KeyError, Keymap, Leader, action, entries, leader_key,
};
use gpui::Keystroke;

use crate::features::settings::store::config_path;

/// The keymap file's name, beside `desktop.toml` (docs/build.md).
const FILE: &str = "desktop-keys.toml";

/// How many actions the palette remembers.
const RECENT: usize = 20;

/// What the window does with a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Not ours: the terminal gets it.
    Pass,
    /// Ours and done (the island moved or closed).
    Handled,
    Run(&'static str),
}

pub struct Keys {
    pub keymap: Keymap,
    pub leader: Leader,
    /// Ids, most recent first.
    recent: Vec<&'static str>,
}

impl Default for Keys {
    fn default() -> Self {
        Keys::from_text("")
    }
}

impl Keys {
    /// The keymap of `text`, the contents of the keymap file.
    pub fn from_text(text: &str) -> Keys {
        let keymap = Keymap::load(text, cfg!(target_os = "macos"));
        for err in &keymap.errors {
            tracing::warn!("{FILE}: {err}");
        }
        Keys {
            keymap,
            leader: Leader::default(),
            recent: Vec::new(),
        }
    }

    /// The keymap file beside `desktop.toml`; a missing file means the defaults.
    pub fn load() -> Keys {
        let path = config_path(|k| std::env::var(k).ok()).map(|p| p.with_file_name(FILE));
        Keys::from_text(&path.as_deref().map(read).unwrap_or_default())
    }

    /// Where the keymap file is, for the error row.
    pub fn file_name() -> &'static str {
        FILE
    }

    pub fn errors(&self) -> &[KeyError] {
        &self.keymap.errors
    }

    pub fn entries(&self, ctx: &Context) -> Vec<Entry> {
        entries(&self.keymap, ctx)
    }

    pub fn recent(&self) -> &[&'static str] {
        &self.recent
    }

    /// `id` just ran: it goes first in the palette's empty query.
    pub fn ran(&mut self, id: &'static str) {
        self.recent.retain(|r| *r != id);
        self.recent.insert(0, id);
        self.recent.truncate(RECENT);
    }

    /// While the island is open every key is its own. Otherwise a chord bound
    /// to an enabled action runs it; any other key goes on to the terminal.
    pub fn on_key(&mut self, ks: &Keystroke, ctx: &Context) -> Press {
        if self.leader.is_open() {
            let Some(key) = leader_key(&ks.key, ks.key_char.as_deref()) else {
                return Press::Handled;
            };
            return match self.leader.press(key, ctx) {
                aval_desktop_core::keys::Outcome::Run(id) => Press::Run(id),
                _ => Press::Handled,
            };
        }
        let chord = Chord {
            cmd: ks.modifiers.platform,
            ctrl: ks.modifiers.control,
            alt: ks.modifiers.alt,
            shift: ks.modifiers.shift,
            key: ks.key.clone(),
        };
        match self.keymap.action_for(&chord).and_then(action) {
            Some(a) if a.enabled(ctx) => Press::Run(a.id),
            _ => Press::Pass,
        }
    }
}

fn read(path: &Path) -> String {
    match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => {
            tracing::warn!("{} not read: {err}", path.display());
            String::new()
        }
    }
}
