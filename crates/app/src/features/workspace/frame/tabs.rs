//! Tabs, spaces and pane focus: the actions that switch what the window shows
//! (locally, like a click) and the inline rename.

use aval_desktop_core::nav;
use aval_desktop_core::workspace::Toward;
use gpui::{Context, Window};

use super::FrameView;

impl FrameView {
    /// Runs `id` when it is a tab, space or pane-focus action; false when not.
    pub(super) fn tab_action(
        &mut self,
        id: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match id {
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

    /// Shows tab `id`, on its first pane, with the focus in its terminal.
    fn show_tab(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if let Some(id) = id {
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
            self.focus_pending = true;
            self.rebuild(cx);
        }
    }
}
