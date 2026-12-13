//! The actions that change core's model (G1): the window sends the call and
//! waits for `model.changed`; it never edits the tree itself.

use aval_desktop_core::i18n::t_with;
use aval_desktop_core::workspace::{Dir, Toward};
use aval_desktop_protocol::types::CellSize;
use futures::future::Either;
use gpui::{Context, Window};

use super::{FrameView, PaneBox};
use crate::features::app_life::dialogs as guard_dialogs;
use crate::features::app_life::guard::Pending;
use crate::features::workspace::commands::{Cmd, Reply};

/// How far one resize key moves a border, in thousandths.
const STEP: i32 = 50;

/// Where a `pane.swap_*` or `pane.resize_*` action points.
fn toward(id: &str) -> Option<Toward> {
    Some(match id.rsplit('_').next()? {
        "left" => Toward::Left,
        "right" => Toward::Right,
        "up" => Toward::Up,
        "down" => Toward::Down,
        _ => return None,
    })
}

impl FrameView {
    /// Runs `id` when it is one of the model actions; false when it is not.
    pub(super) fn model_action(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.ws.tree.model {
            return false;
        }
        match id {
            "pane.split_right" => self.split(Dir::Row, window, cx),
            "pane.split_down" => self.split(Dir::Column, window, cx),
            "pane.swap_left" | "pane.swap_right" | "pane.swap_up" | "pane.swap_down" => {
                self.swap(toward(id), window, cx)
            }
            "pane.resize_left" | "pane.resize_right" | "pane.resize_up" | "pane.resize_down" => {
                self.resize(toward(id), window, cx)
            }
            "tab.new" => self.new_tab(window, cx),
            "tab.close" => self.close_tab(window, cx),
            "space.new" => self.new_space(window, cx),
            _ => return false,
        }
        true
    }

    pub(super) fn focused_box(&self) -> Option<PaneBox> {
        let mut boxes = self.model.columns.iter().flat_map(|c| &c.panes);
        boxes.find(|p| p.focused).cloned()
    }

    pub(super) fn cwd_of(&self, terminal: &str) -> String {
        let tabs = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        let mut terminals = tabs.flat_map(|t| t.panes.values());
        terminals
            .find(|t| t.id == terminal)
            .map_or_else(|| "/".to_string(), |t| t.cwd.clone())
    }

    /// The cells the pane of `terminal` shows now: a new terminal starts as
    /// big, so its program lays out right the first time.
    fn cells_of(&self, terminal: &str, cx: &Context<Self>) -> Option<CellSize> {
        self.terminals.get(terminal)?.read(cx).cells()
    }

    fn split(&mut self, dir: Dir, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.focused_box() else {
            return;
        };
        let from = self.cwd_of(&pane.terminal);
        let cmd = Cmd::Split {
            cwd: self.terminal_start(from, cx),
            size: self.cells_of(&pane.terminal, cx),
            pane: pane.id,
            dir,
        };
        self.command(cmd, window, cx);
    }

    /// Moves the focused pane beside its neighbour that way: core closes it and
    /// splits the neighbour with it.
    fn swap(&mut self, to: Option<Toward>, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(pane), Some(to), Some(layout)) = (self.focused_box(), to, self.layout_of_tab())
        else {
            return;
        };
        if let Some((target, dir)) = layout.neighbour(&pane.id, to) {
            let cmd = Cmd::Move {
                pane: pane.id,
                target,
                dir,
            };
            self.command(cmd, window, cx);
        }
    }

    fn resize(&mut self, to: Option<Toward>, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(pane), Some(to)) = (self.focused_box(), to) else {
            return;
        };
        let (dir, delta) = match to {
            Toward::Left => (Dir::Row, -STEP),
            Toward::Right => (Dir::Row, STEP),
            Toward::Up => (Dir::Column, -STEP),
            Toward::Down => (Dir::Column, STEP),
        };
        let cmd = Cmd::Resize {
            pane: pane.id,
            dir,
            delta,
        };
        self.command(cmd, window, cx);
    }

    /// The layout of the tab shown, as core sent it.
    pub(super) fn layout_of_tab(&self) -> Option<aval_desktop_core::workspace::Node> {
        let tab = self.model.tab.as_deref()?;
        let mut tabs = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        tabs.find(|t| t.id == tab).map(|t| t.layout.clone())
    }

    fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // No space yet: make one; it gets its first tab from `settled`.
        let Some(workspace) = self.model.space.clone() else {
            return self.new_space(window, cx);
        };
        let focused = self.focused_box();
        let from = focused.as_ref().map(|p| self.cwd_of(&p.terminal));
        let cwd = match from {
            Some(from) => self.terminal_start(from, cx),
            None => self.start_cwd(None),
        };
        let cmd = Cmd::NewTab {
            workspace,
            cwd,
            size: focused.and_then(|p| self.cells_of(&p.terminal, cx)),
        };
        self.command(cmd, window, cx);
    }

    /// Closes every pane of the tab shown; core drops the tab with its last pane.
    fn close_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panes: Vec<String> = self
            .model
            .columns
            .iter()
            .flat_map(|c| &c.panes)
            .map(|p| p.id.clone())
            .collect();
        self.close_panes(panes, window, cx);
    }

    fn new_space(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let spaces = self
            .ws
            .tree
            .workspaces
            .iter()
            .filter(|w| w.id != aval_desktop_core::workspace::BG)
            .count();
        let name = t_with(
            "workspace.default_name",
            &[("n", &(spaces + 1).to_string())],
        );
        self.command(Cmd::NewSpace { name }, window, cx);
    }

    /// Closes `pane` through core; `children` also stops what its terminal started.
    pub(super) fn close_pane(
        &mut self,
        pane: &str,
        children: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cmd = Cmd::Close {
            pane: pane.to_string(),
            children,
        };
        if let Some(closed) = self.closed_pane(pane) {
            self.guard.closing.insert(pane.to_string(), closed);
        }
        self.command(cmd, window, cx);
    }

    /// Sends `cmd` in the background and acts on core's answer. With no core
    /// wired (a window without a socket) it only says so in the log.
    pub(super) fn command(&mut self, cmd: Cmd, window: &mut Window, cx: &mut Context<Self>) {
        let Some(caller) = self.guard.caller.clone() else {
            tracing::info!("{cmd:?}: no core wired");
            return;
        };
        let task = caller(cx.background_executor(), cmd.clone());
        let limit = self.guard.timeout;
        cx.spawn_in(window, async move |this, cx| {
            let timer = cx.background_executor().timer(limit);
            let reply = match futures::future::select(task, timer).await {
                Either::Left((reply, _)) => reply,
                Either::Right(_) => Reply::Failed("core did not answer".into()),
            };
            this.update_in(cx, |view, window, cx| view.settled(&cmd, reply, window, cx))
                .ok();
        })
        .detach();
    }

    /// What core's answer to `cmd` means for the window.
    pub(super) fn settled(
        &mut self,
        cmd: &Cmd,
        reply: Reply,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Cmd::Close { pane, .. } = cmd {
            // Only a close core accepted can be undone.
            let closed = self.guard.closing.remove(pane);
            if let (Some(closed), Reply::Done) = (closed, &reply) {
                self.show_notice(closed.name.clone(), cx);
                self.closed.push(closed);
            }
        }
        match (cmd, reply) {
            (
                Cmd::Close {
                    pane,
                    children: false,
                },
                Reply::HasChildren,
            ) => self.ask_close(pane, window, cx),
            // A space with no tab draws nothing: give it its first.
            (Cmd::NewSpace { .. }, Reply::Space(workspace)) => {
                self.model.space = Some(workspace.clone());
                let cmd = Cmd::NewTab {
                    workspace,
                    cwd: self.start_cwd(None),
                    size: None,
                };
                self.command(cmd, window, cx);
            }
            (Cmd::NewTab { .. }, Reply::Tab(tab)) => {
                self.selection.pick_tab(&tab);
                self.focus_pending = true;
            }
            (_, Reply::Failed(why)) => tracing::warn!("{cmd:?} failed: {why}"),
            _ => {}
        }
        cx.notify();
    }

    /// The terminal under the pane has helpers running: ask before stopping them.
    fn ask_close(&mut self, pane: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(terminal) = self
            .model
            .columns
            .iter()
            .flat_map(|c| &c.panes)
            .find(|p| p.id == pane)
            .map(|p| p.terminal.clone())
        else {
            return;
        };
        let name = self
            .program_of(&terminal)
            .unwrap_or_else(|| terminal.clone());
        self.guard.pending = Some(Pending::ClosePaneTree {
            pane: pane.to_string(),
            terminal,
        });
        let request = aval_desktop_core::app_life::ask_close_pane(super::OPENER);
        self.show_dialog(request, guard_dialogs::close_pane(&name), window, cx);
    }
}
