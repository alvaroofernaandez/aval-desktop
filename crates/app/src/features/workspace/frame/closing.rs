//! Closing panes: what a close leaves to reopen, and the one question a tab
//! close asks when an agent works in it.

use aval_desktop_core::app_life::{AgentState, Close, Closed, close_panes};

use super::{FrameView, OPENER, Probing, program};
use crate::features::app_life::dialogs as guard_dialogs;
use crate::features::app_life::guard::{Found, Pending};
use gpui::{Context, Window};

impl FrameView {
    /// What closing `pane` leaves to reopen it, from core's tree.
    pub(super) fn closed_pane(&self, pane: &str) -> Option<Closed> {
        self.ws.tree.workspaces.iter().find_map(|space| {
            space.tabs.iter().find_map(|tab| {
                let terminal = tab.panes.get(pane)?;
                Some(Closed {
                    name: program(terminal),
                    tab: tab.id.clone(),
                    workspace: space.id.clone(),
                    command: terminal.command.clone(),
                    cwd: terminal.cwd.clone(),
                })
            })
        })
    }

    /// The terminal of `pane`, from core's tree.
    fn terminal_in(&self, pane: &str) -> Option<String> {
        let mut tabs = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        tabs.find_map(|t| t.panes.get(pane)).map(|t| t.id.clone())
    }

    /// Closes the panes of a tab. A working agent among them asks once first;
    /// with no core wired, or none that answers "works", they close at once.
    pub(super) fn close_panes(
        &mut self,
        panes: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids = panes.clone();
        let asked = self.probe_core(window, cx, move |view, found, window, cx| {
            view.settle_close_panes(ids, found, window, cx);
        });
        if asked == Probing::NotWired {
            for pane in panes {
                self.close_pane(&pane, false, window, cx);
            }
        }
    }

    /// What `found` means for closing `panes`. A core that did not answer
    /// keeps them: nothing is stopped on a guess.
    fn settle_close_panes(
        &mut self,
        panes: Vec<String>,
        found: Found,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let running = match found {
            Found::Known(running) => running,
            Found::Unreachable => Default::default(),
            Found::Unknown => {
                tracing::warn!("core did not say what works: the tab stays");
                return;
            }
        };
        let state_of = |pane: &str| {
            let terminal = self.terminal_in(pane)?;
            running.agents.iter().find(|a| a.terminal == terminal)
        };
        let states = panes.iter().map(|p| state_of(p).map(|a| a.state));
        match close_panes(states, OPENER) {
            Close::Now => {
                for pane in panes {
                    self.close_pane(&pane, false, window, cx);
                }
            }
            Close::Ask(request) => {
                let working = |pane: &&String| {
                    matches!(
                        state_of(pane).map(|a| a.state),
                        Some(AgentState::Working | AgentState::Blocked)
                    )
                };
                let name = panes
                    .iter()
                    .find(working)
                    .and_then(|p| self.terminal_in(p))
                    .and_then(|t| self.program_of(&t))
                    .unwrap_or_default();
                self.guard.pending = Some(Pending::CloseTab { panes });
                self.show_dialog(request, guard_dialogs::close_pane(&name), window, cx);
            }
        }
    }
}
