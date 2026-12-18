//! A secret ask (#14) saves through the aval CLI in an app-owned core terminal.
//! The person types the value there, with echo off. The app never holds the
//! value: the answer is the name and whether the terminal ended well.

use aval_desktop_core::dialogs::ask::{Press, Reply};
use gpui::{AppContext, Context, Entity};

use super::super::FrameView;
use super::SecretWait;
use crate::features::terminal::view::TerminalView;

impl FrameView {
    /// `Guardar` or `Generar`: runs the secret's command off the UI thread.
    pub(super) fn run_secret(&mut self, press: Press, cx: &mut Context<Self>) {
        let Some((run, wait)) = self.asks.secrets.clone() else {
            return;
        };
        let Some(ask) = self.asks.list.iter().find(|a| a.shown_now()) else {
            return;
        };
        let (Some(argv), None) = (ask.secret_command(press.clone()), &self.asks.terminal) else {
            return;
        };
        let id = ask.id().to_string();
        let cwd = self.focused_cwd();
        let typed = press == Press::SaveSecret;
        let task = cx.background_spawn(async move { run(&argv, &cwd) });
        cx.spawn(async move |this, cx| {
            // A run core refused leaves the card as it was.
            let Some(terminal) = task.await else {
                return;
            };
            let _ = this.update(cx, |frame, cx| {
                frame.secret_started(id, terminal, typed, wait, cx)
            });
        })
        .detach();
    }

    fn secret_started(
        &mut self,
        ask: String,
        terminal: String,
        typed: bool,
        wait: SecretWait,
        cx: &mut Context<Self>,
    ) {
        // Only `set` reads from the terminal: it shows in the card and takes the keys.
        let view = match (&self.core, typed) {
            (Some((socket, font)), true) => {
                TerminalView::spawn(socket, &terminal, self.theme, *font, cx).ok()
            }
            _ => None,
        };
        self.asks.focus_terminal = view.is_some();
        self.asks.terminal = Some(view);
        let task = cx.background_spawn(async move { wait(&terminal) });
        cx.spawn(async move |this, cx| {
            let code = task.await;
            let _ = this.update(cx, |frame, cx| {
                frame.asks.terminal = None;
                frame.asks.focus_now = true;
                let ask = frame.asks.list.iter_mut().find(|a| a.id() == ask);
                if let Some(Reply::Ui { id, rev, answer }) =
                    ask.and_then(|a| a.secret_done(code == Some(0)))
                {
                    frame.send(id, rev, answer, cx);
                }
                frame.retitle(cx);
            });
        })
        .detach();
    }

    /// The terminal the value is typed into, while it runs.
    pub(super) fn secret_view(&self) -> Option<Entity<TerminalView>> {
        self.asks.terminal.clone().flatten()
    }

    /// The folder of the focused pane: `set` clears the project's pending mark there.
    fn focused_cwd(&self) -> String {
        let pane = self.model.columns.iter().flat_map(|c| &c.panes);
        let id = pane
            .filter(|p| p.focused)
            .map(|p| p.terminal.clone())
            .next();
        let spaces = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        let mut all = spaces.flat_map(|t| t.panes.values());
        all.find(|t| Some(&t.id) == id.as_ref())
            .map(|t| t.cwd.clone())
            .unwrap_or_default()
    }
}
