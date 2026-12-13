//! A folder that is gone: a new terminal starts in the workspace folder and
//! the notice says so.

use std::time::Duration;

use aval_desktop_core::app_life::{CLOSED_NOTICE_SECS, Folder, Kind, resolve_folder};
use aval_desktop_core::i18n::t;
use gpui::{Context, IntoElement, Window, div, prelude::*, px};

use super::{FrameView, OPENER};
use crate::features::app_life::dialogs as guard_dialogs;
use crate::features::app_life::guard::Pending;
use crate::features::workspace::commands::Cmd;
use crate::theme::colors::Colors;

impl FrameView {
    /// The notice on screen about a terminal that started elsewhere.
    pub fn folder_notice(&self) -> Option<String> {
        self.guard
            .folder_notice
            .as_ref()
            .map(|(_, text)| text.clone())
    }

    /// Where a terminal started from `cwd` begins: there when the folder is
    /// still there, else in the folder of the workspace, with a notice.
    pub(super) fn terminal_start(&mut self, cwd: String, cx: &mut Context<Self>) -> String {
        let space = self.model.space.clone().unwrap_or_default();
        let workspace = self.workspace_folder(&space);
        let exists = |path: &str| self.guard.folder_exists(path);
        let start = match resolve_folder(&cwd, &workspace, Kind::Terminal, exists) {
            Folder::Here(cwd) => return cwd,
            Folder::Fallback { cwd } => cwd,
            // Not even the workspace folder: the home folder, as with no pane.
            Folder::Card { .. } => self.start_cwd(None),
        };
        let id = self
            .guard
            .folder_notice
            .as_ref()
            .map_or(0, |(id, _)| id + 1);
        self.guard.folder_notice = Some((id, t("app_life.folder.notice")));
        cx.spawn(async move |this, cx| {
            let wait = Duration::from_secs(CLOSED_NOTICE_SECS);
            cx.background_executor().timer(wait).await;
            this.update(cx, |view, cx| {
                if view
                    .guard
                    .folder_notice
                    .as_ref()
                    .is_some_and(|(n, _)| *n == id)
                {
                    view.guard.folder_notice = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        start
    }
}

impl FrameView {
    /// Asks what to do when the agent tab shown has a folder that is gone,
    /// once per tab until "Reintentar".
    pub(super) fn check_folder_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.host.is_open() || self.guard.pending.is_some() {
            return;
        }
        let (Some(space), Some(tab)) = (self.model.space.clone(), self.model.tab.clone()) else {
            return;
        };
        if self.guard.carded.contains(&tab) {
            return;
        }
        let missing = self.model.columns.iter().flat_map(|c| &c.panes).find(|p| {
            let agent = self
                .ws
                .agents
                .entries()
                .iter()
                .any(|a| a.terminal == p.terminal);
            agent && !self.guard.folder_exists(&self.cwd_of(&p.terminal))
        });
        let Some(path) = missing.map(|p| self.cwd_of(&p.terminal)) else {
            return;
        };
        let panes = self.model.columns.iter().flat_map(|c| &c.panes);
        let panes = panes.map(|p| p.id.clone()).collect();
        self.guard.carded.insert(tab.clone());
        self.guard.pending = Some(Pending::TabFolder {
            tab,
            workspace: space,
            panes,
        });
        let request = guard_dialogs::folder_request(OPENER);
        self.show_dialog(request, guard_dialogs::folder(&path), window, cx);
    }

    /// A button of the card of an agent tab.
    pub(super) fn folder_card_done(
        &mut self,
        button: &str,
        tab: String,
        workspace: String,
        panes: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            // The next frame looks again.
            "retry" => {
                self.guard.carded.remove(&tab);
            }
            "new" => {
                let cwd = self.workspace_folder(&workspace);
                let cmd = Cmd::NewTab {
                    workspace,
                    cwd,
                    size: None,
                };
                self.command(cmd, window, cx);
                for pane in panes {
                    self.close_pane(&pane, true, window, cx);
                }
            }
            _ => {
                for pane in panes {
                    self.close_pane(&pane, true, window, cx);
                }
            }
        }
    }
}

/// The notice at the bottom of the window.
pub(super) fn notice(text: String, c: &'static Colors) -> impl IntoElement {
    div()
        .absolute()
        .bottom(px(24.))
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .p(px(12.))
                .rounded(px(12.))
                .border_1()
                .border_color(c.border)
                .bg(c.raised)
                .text_color(c.warn)
                .child(text),
        )
}
