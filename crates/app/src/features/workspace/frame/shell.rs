//! The window shell: the panels the user can hide, the start folder of a new
//! terminal, the keys that act on the window itself and the shortcuts sheet.

use std::path::{Path, PathBuf};
use std::time::Duration;

use aval_desktop_core::shell::{Chrome, help, start_folder};
use gpui::{AppContext, Context, Entity, Focusable, Window};

use super::FrameView;
use crate::features::agents::sounds;
use crate::features::help::view::{HelpEvent, HelpView};
use crate::features::settings::store::{load_state, save_chrome};

/// A toggle is written this long after the last one.
const SAVE_AFTER: Duration = Duration::from_secs(1);

/// What the shell remembers: the home folder, the sidebar, where the panels
/// are kept and the sheet while it is open.
#[derive(Default)]
pub(super) struct Shell {
    pub(super) home: Option<String>,
    pub(super) sidebar_hidden: bool,
    path: Option<PathBuf>,
    /// Counts toggles, so only the last of a burst writes.
    saves: u64,
    help: Option<Entity<HelpView>>,
    pub(super) usage: Option<Entity<crate::features::usage::view::UsageView>>,
}

impl FrameView {
    /// The home folder a new terminal starts in when no pane is focused.
    pub fn with_home(mut self, home: Option<String>) -> Self {
        self.set_home(home);
        self
    }

    pub fn set_home(&mut self, home: Option<String>) {
        self.shell.home = home;
    }

    pub fn sidebar_shown(&self) -> bool {
        !self.shell.sidebar_hidden
    }

    pub fn right_panel_open(&self) -> bool {
        self.agents_open
    }

    pub fn help_open(&self) -> bool {
        self.shell.help.is_some()
    }

    /// Where a new terminal starts: `focused`'s folder, else home, else `/`.
    pub(super) fn start_cwd(&self, focused: Option<&str>) -> String {
        start_folder(focused, self.shell.home.as_deref())
    }

    /// Reads the panels from the `state.json` at `path` and keeps them there.
    pub(super) fn keep_chrome_in(&mut self, path: &Path) {
        let chrome = load_state(path).chrome;
        self.shell.sidebar_hidden = chrome.sidebar_hidden;
        self.agents_open = chrome.right_open;
        if chrome.right_open {
            self.sounds = Some(sounds::on_disk());
        }
        self.shell.path = Some(path.to_path_buf());
    }

    pub(super) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.shell.sidebar_hidden = !self.shell.sidebar_hidden;
        self.save_chrome(cx);
    }

    /// The right panel is the agents panel.
    pub(super) fn toggle_right(&mut self, cx: &mut Context<Self>) {
        self.agents_open = !self.agents_open;
        // notify.toml is read when core starts: look again each time the panel opens.
        self.sounds = self.agents_open.then(sounds::on_disk);
        self.panel_focus = self.agents_open;
        self.save_chrome(cx);
    }

    /// Writes the panels to `state.json` off the UI thread, once toggling stops.
    fn save_chrome(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.shell.path.clone() else {
            return;
        };
        self.shell.saves += 1;
        let generation = self.shell.saves;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_AFTER).await;
            let chrome = this.update(cx, |this, _| {
                (this.shell.saves == generation).then_some(Chrome {
                    sidebar_hidden: this.shell.sidebar_hidden,
                    right_open: this.agents_open,
                })
            });
            if let Ok(Some(chrome)) = chrome {
                cx.background_executor()
                    .spawn(async move {
                        if let Err(err) = save_chrome(&path, chrome) {
                            tracing::warn!("state.json not written: {err}");
                        }
                    })
                    .await;
            }
        })
        .detach();
    }

    /// Opens the shortcuts sheet; it takes the focus until Esc.
    pub(super) fn open_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shell.help.is_some() {
            return;
        }
        let (sections, theme) = (help(&self.keys.keymap), self.theme);
        let view = cx.new(|cx| HelpView::new(sections, theme, cx));
        window.focus(&view.read(cx).focus_handle(cx), cx);
        cx.subscribe_in(&view, window, |this, _, _: &HelpEvent, _, cx| {
            this.shell.help = None;
            this.focus_pending = true;
            cx.notify();
        })
        .detach();
        self.shell.help = Some(view);
    }

    pub(super) fn help_view(&self) -> Option<Entity<HelpView>> {
        self.shell.help.clone()
    }
}
