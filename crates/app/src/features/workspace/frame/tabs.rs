//! Tabs, spaces and pane focus: the actions that switch what the window shows
//! (locally, like a click) and the inline rename.

use aval_desktop_core::nav::{self, Rename, Target};
use aval_desktop_core::workspace::{BG, Toward};
use gpui::{Context, KeyDownEvent, Window};

use super::{FrameModel, FrameView};
use crate::features::workspace::commands::Cmd;
use crate::features::workspace::sidebar::SidebarEdit;
use crate::features::workspace::titlebar;

impl FrameView {
    /// Runs `id` when it is a tab, space or pane-focus action; false when not.
    pub(super) fn tab_action(
        &mut self,
        id: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match id {
            "tab.rename" => {
                if let Some(tab) = self.model.tab.clone() {
                    self.begin_rename(Target::Tab(tab), cx);
                }
            }
            "space.rename" => {
                if let Some(space) = self.model.space.clone() {
                    self.begin_rename(Target::Space(space), cx);
                }
            }
            "tab.next" => self.step_tab(1, cx),
            "tab.prev" => self.step_tab(-1, cx),
            "space.next" => self.step_space(1, cx),
            "space.prev" => self.step_space(-1, cx),
            "pane.go_left" => self.go(Toward::Left, cx),
            "pane.go_right" => self.go(Toward::Right, cx),
            "pane.go_up" => self.go(Toward::Up, cx),
            "pane.go_down" => self.go(Toward::Down, cx),
            _ if id.starts_with("tab.select_") => self.select_tab(nav::digit(id), cx),
            _ if id.starts_with("space.select_") => self.select_space(nav::digit(id), cx),
            _ => return false,
        }
        true
    }

    fn step_tab(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = self
            .model
            .tab
            .as_deref()
            .and_then(|tab| nav::step_tab(&self.ws.tree, tab, delta));
        self.show_tab(next, cx);
    }

    fn select_tab(&mut self, n: Option<usize>, cx: &mut Context<Self>) {
        let tab = self.model.tab.as_deref().zip(n);
        let next = tab.and_then(|(tab, n)| nav::nth_tab(&self.ws.tree, tab, n));
        self.show_tab(next, cx);
    }

    fn step_space(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = self
            .model
            .space
            .as_deref()
            .and_then(|space| nav::step_space(&self.ws.tree, space, delta));
        self.show_space(next, cx);
    }

    fn select_space(&mut self, n: Option<usize>, cx: &mut Context<Self>) {
        let next = n.and_then(|n| nav::nth_space(&self.ws.tree, n));
        self.show_space(next, cx);
    }

    fn go(&mut self, to: Toward, cx: &mut Context<Self>) {
        let (Some(pane), Some(layout)) = (self.focused_box(), self.layout_of_tab()) else {
            return;
        };
        if let Some(target) = nav::go(&layout, &pane.id, to) {
            self.selection.pick_pane(&target);
            self.focus_pending = true;
            self.rebuild(cx);
        }
    }

    /// The id of tab `n` of the space shown.
    fn tab_at(&self, n: usize) -> Option<&str> {
        let space = self.model.space.as_deref()?;
        let space = self.ws.tree.workspaces.iter().find(|w| w.id == space)?;
        space.tabs.get(n).map(|t| t.id.as_str())
    }

    /// A click on tab `n` of the bar.
    pub(super) fn pick_tab_at(&mut self, n: usize, cx: &mut Context<Self>) {
        let id = self.tab_at(n).map(str::to_string);
        self.show_tab(id, cx);
    }

    /// The close button of tab `n`: closes each of its panes, as `tab.close`
    /// does for the one shown. Core drops the tab with its last pane.
    pub(super) fn close_tab_at(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ws.tree.model {
            return;
        }
        let tabs = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        let id = self.tab_at(n);
        let panes: Vec<String> = tabs
            .filter(|t| Some(t.id.as_str()) == id)
            .flat_map(|t| t.layout.panes())
            .map(str::to_string)
            .collect();
        for pane in panes {
            self.close_pane(&pane, false, window, cx);
        }
    }

    /// A double click on tab `n` of the bar: the tab is shown, then renamed.
    pub(super) fn rename_tab_at(&mut self, n: usize, cx: &mut Context<Self>) {
        if let Some(id) = self.tab_at(n).map(str::to_string) {
            self.rename_picked(Target::Tab(id), cx);
        }
    }

    /// A double click on a row: it is shown, then renamed.
    pub(super) fn rename_picked(&mut self, target: Target, cx: &mut Context<Self>) {
        match &target {
            Target::Tab(id) => self.show_tab(Some(id.clone()), cx),
            Target::Space(id) => self.show_space(Some(id.clone()), cx),
        }
        self.begin_rename(target, cx);
    }

    /// Opens the name of `target` for typing. Only core's model can rename, and
    /// `bg` is a name the app gives, not core's.
    fn begin_rename(&mut self, target: Target, cx: &mut Context<Self>) {
        if !self.ws.tree.model {
            return;
        }
        let spaces = &self.ws.tree.workspaces;
        let name = match &target {
            Target::Tab(id) => spaces
                .iter()
                .flat_map(|w| &w.tabs)
                .find(|t| t.id == *id)
                .map(|t| t.name.clone()),
            Target::Space(id) => spaces
                .iter()
                .find(|w| w.id == *id && w.id != BG)
                .map(|w| w.name.clone()),
        };
        if let Some(name) = name {
            self.rename = Some(Rename::new(target, &name));
            self.rebuild(cx);
        }
    }

    /// Shows the name being typed in the title bar and the sidebar.
    pub(super) fn apply_edit(&mut self, model: &mut FrameModel) {
        let Some(rename) = &self.rename else {
            return;
        };
        let (text, invalid) = (rename.text.clone(), rename.refused);
        let (id, shown) = match &rename.target {
            Target::Tab(id) => (id, model.tab.as_ref() == Some(id)),
            Target::Space(id) => (id, model.space.as_ref() == Some(id)),
        };
        if !shown {
            // What it names is not on screen any more: nothing to type over.
            self.rename = None;
            return;
        }
        let bar = titlebar::Edit {
            text: text.clone(),
            invalid,
        };
        match rename.target {
            Target::Tab(_) => model.titlebar.edit_tab = Some(bar),
            Target::Space(_) => model.titlebar.edit_space = Some(bar),
        }
        model.sidebar.edit = Some(SidebarEdit {
            id: id.clone(),
            text,
            invalid,
        });
    }

    /// A key while a name is typed; true when the rename took it. Chords with
    /// Cmd, Ctrl or Alt are not text: they go on to the keymap.
    pub(super) fn rename_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(rename) = &mut self.rename else {
            return false;
        };
        let key = &ev.keystroke;
        let m = key.modifiers;
        if m.control || m.platform || m.alt {
            return false;
        }
        match key.key.as_str() {
            "escape" => self.rename = None,
            "enter" => {
                if let Some(name) = rename.commit() {
                    let cmd = match &rename.target {
                        Target::Tab(id) => Cmd::RenameTab {
                            id: id.clone(),
                            name,
                        },
                        Target::Space(id) => Cmd::RenameSpace {
                            id: id.clone(),
                            name,
                        },
                    };
                    self.rename = None;
                    self.command(cmd, window, cx);
                }
            }
            "backspace" => rename.backspace(),
            _ => {
                if let Some(text) = &key.key_char {
                    rename.type_text(text);
                }
            }
        }
        self.rebuild(cx);
        true
    }

    pub fn sidebar_entity(&self) -> Option<gpui::Entity<super::SidebarView>> {
        self.sidebar.clone()
    }

    /// Shows tab `id`, on its first pane, with the focus in its terminal.
    fn show_tab(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if let Some(id) = id {
            self.rename = None;
            self.selection.pick_tab(&id);
            self.focus_pending = true;
            self.rebuild(cx);
        }
    }

    /// Shows the first tab of space `id`.
    fn show_space(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if let Some(id) = id
            && self.selection.pick_space(&self.ws.tree, &id)
        {
            self.rename = None;
            self.focus_pending = true;
            self.rebuild(cx);
        }
    }
}
