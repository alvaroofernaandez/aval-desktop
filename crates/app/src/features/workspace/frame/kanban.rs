//! The kanban over the pane area (#13): opened on the focused pane's folder,
//! read from `gh` and `task.ls` when it opens and on "Sincronizar con GitHub",
//! never on a timer. Agent cards follow the roster the window already keeps.

use std::sync::Arc;

use gpui::{AppContext, Context, Entity, Focusable, Subscription, Window};

use super::{FrameView, wall_now};
use crate::features::kanban::gh::{self, Cli, Gh};
use crate::features::kanban::session::{Loaded, Session};
use crate::features::kanban::view::{KanbanEvent, KanbanView};
use crate::features::kanban::{start, tasks};
use aval_desktop_core::i18n::t;
use aval_desktop_core::kanban::{AGENT_COMMAND, Column, MovePlan, Tab};
use aval_desktop_protocol::path::runs_dir;

/// What the window keeps of the board: the `gh` it runs, and the open view.
pub(super) struct Wiring {
    gh: Arc<dyn Gh>,
    open: Option<Open>,
}

struct Open {
    view: Entity<KanbanView>,
    cwd: String,
    _events: Subscription,
}

impl Default for Wiring {
    fn default() -> Self {
        Wiring {
            gh: Arc::new(Cli),
            open: None,
        }
    }
}

impl FrameView {
    /// Runs `gh` through `gh` instead of the real binary (tests).
    pub fn set_kanban_gh(&mut self, gh: Arc<dyn Gh>) {
        self.kanban.gh = gh;
    }

    /// Whether the board is open.
    pub fn kanban_open(&self) -> bool {
        self.kanban.open.is_some()
    }

    /// `kanban.open`: opens the board on the focused pane's folder, or closes it.
    pub(super) fn toggle_kanban(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kanban.open.take().is_some() {
            self.focus_pending = true;
            cx.notify();
            return;
        }
        let cwd = match self.focused_box() {
            Some(pane) => self.cwd_of(&pane.terminal),
            None => self.start_cwd(None),
        };
        let view = cx.new(|cx| KanbanView::new(Session::new(), self.theme, wall_now(), cx));
        window.focus(&view.read(cx).focus_handle(cx), cx);
        let events = cx.subscribe(&view, |this, _, ev: &KanbanEvent, cx| match ev {
            KanbanEvent::Close => {
                this.kanban.open = None;
                this.focus_pending = true;
                cx.notify();
            }
            KanbanEvent::Sync => this.sync_kanban(cx),
            KanbanEvent::Write(plan) => this.write_kanban(plan.clone(), cx),
        });
        self.kanban.open = Some(Open {
            view,
            cwd,
            _events: events,
        });
        self.sync_kanban(cx);
        cx.notify();
    }

    /// Writes a confirmed move on the background executor, then tells the
    /// view and reads GitHub again.
    fn write_kanban(&mut self, plan: MovePlan, cx: &mut Context<Self>) {
        let Some(open) = &self.kanban.open else {
            return;
        };
        let (view, cwd, gh) = (open.view.clone(), open.cwd.clone(), self.kanban.gh.clone());
        let socket = self.review_socket.clone();
        let starts = plan.starts_agent().then_some((socket, plan.number));
        let repo = cwd.clone();
        let task = cx.background_spawn(async move { gh::write(&*gh, &cwd, &plan) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let written = result.is_ok();
            view.update(cx, |v, cx| {
                v.session.written(result);
                cx.notify();
            });
            if let (true, Some((socket, number))) = (written, starts) {
                let started = cx
                    .background_spawn(async move {
                        let socket = socket.ok_or_else(|| t("kanban.start.no_core"))?;
                        let command = AGENT_COMMAND
                            .iter()
                            .map(|s| s.to_string())
                            .collect::<Vec<_>>();
                        start::start(&socket, &repo, number, &command).map_err(|e| e.to_string())
                    })
                    .await;
                view.update(cx, |v, cx| {
                    v.session.agent_started(started);
                    cx.notify();
                });
            }
            this.update(cx, |frame, cx| frame.sync_kanban(cx)).ok();
        })
        .detach();
    }

    /// Reads GitHub and core again on the background executor.
    fn sync_kanban(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &self.kanban.open else {
            return;
        };
        let (view, cwd, gh) = (open.view.clone(), open.cwd.clone(), self.kanban.gh.clone());
        let socket = self.review_socket.clone();
        view.update(cx, |v, cx| {
            v.session.begin();
            cx.notify();
        });
        let task = cx.background_spawn(async move {
            let dir = runs_dir(|k| std::env::var(k).ok());
            Loaded {
                gh: gh::read(&*gh, &cwd),
                tasks: socket.and_then(|s| tasks::load(&s, &cwd, dir.as_deref())),
            }
        });
        cx.spawn(async move |_, cx| {
            let loaded = task.await;
            view.update(cx, |v, cx| {
                v.session.finish(loaded, wall_now());
                cx.notify();
            });
        })
        .detach();
    }

    /// The open board, fed the roster, the theme and the clock; none while closed.
    pub(super) fn kanban_view(&self, cx: &mut Context<Self>) -> Option<Entity<KanbanView>> {
        let view = self.kanban.open.as_ref()?.view.clone();
        let (roster, theme) = (self.ws.agents.clone(), self.theme);
        view.update(cx, |v, _| {
            v.roster = roster;
            v.theme = theme;
            v.now = wall_now();
        });
        Some(view)
    }
}

impl FrameView {
    /// A card dropped on a column, as the drag gesture ends. Hook for tests:
    /// the gesture itself needs a pointer.
    pub fn kanban_drop(&mut self, number: u32, to: Column, cx: &mut Context<Self>) {
        if let Some(open) = &self.kanban.open {
            open.view.update(cx, |v, cx| v.dropped(number, to, cx));
        }
    }

    /// The result line of the last move: whether it worked, and its text.
    pub fn kanban_notice(&self, cx: &gpui::App) -> Option<(bool, String)> {
        let view = self.kanban.open.as_ref()?.view.read(cx);
        let n = view.session.notice()?;
        Some((n.ok, n.text.clone()))
    }

    /// The title of the move the board asks to confirm.
    pub fn kanban_pending(&self, cx: &gpui::App) -> Option<String> {
        let view = self.kanban.open.as_ref()?.view.read(cx);
        view.session.pending().map(|p| p.title())
    }

    /// The column of issue `number` on the open board.
    pub fn kanban_column(
        &self,
        number: u32,
        cx: &gpui::App,
    ) -> Option<aval_desktop_core::kanban::Column> {
        let view = self.kanban.open.as_ref()?.view.read(cx);
        let issue = view
            .session
            .board
            .issues
            .iter()
            .find(|i| i.number == number)?;
        Some(aval_desktop_core::kanban::issue_column(issue))
    }

    /// What the open board shows: whether it loads, and its issue cards.
    pub fn kanban_state(&self, cx: &gpui::App) -> Option<(bool, usize)> {
        let view = self.kanban.open.as_ref()?.view.read(cx);
        Some((
            view.session.is_loading(),
            view.session.board.count(Tab::Issues),
        ))
    }
}
