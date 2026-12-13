//! The plan view beside the panes (#11): `plan.open` shows the plan of the
//! focused pane's folder and keeps it current while it is open. The plan file
//! is only read.

use std::path::PathBuf;
use std::time::Duration;

use futures::StreamExt;
use gpui::{AppContext, Context, Div, Entity, Subscription, Window, div, prelude::*, px};

use super::FrameView;
use crate::features::plan::load::{Loaded, find_root, load};
use crate::features::plan::view::{PlanEvent, PlanView, WIDTH};
use aval_desktop_protocol::path::runs_dir;
use aval_desktop_protocol::runs::{Follow, follow};

/// How often the plan file and the run files are looked at.
const LOOK: Duration = Duration::from_millis(500);

/// The open plan view, its folder and what it watches.
pub(super) struct Mount {
    view: Entity<PlanView>,
    root: PathBuf,
    id: u64,
    pick: Option<usize>,
    _follow: Option<Follow>,
    _pick: Subscription,
}

#[derive(Default)]
pub(super) struct Slot {
    open: Option<Mount>,
    serial: u64,
    /// A plan being opened: its first read is on the background executor.
    opening: Option<u64>,
    /// Where run files are read; the state directory when none is set.
    runs: Option<PathBuf>,
}

impl Slot {
    /// The panel to draw beside the panes.
    pub(super) fn panel(&self) -> Option<Div> {
        let view = self.open.as_ref()?.view.clone();
        Some(div().w(px(WIDTH)).h_full().flex_none().child(view))
    }
}

impl Slot {
    fn runs(&self) -> PathBuf {
        self.runs
            .clone()
            .or_else(|| runs_dir(|k| std::env::var(k).ok()))
            .unwrap_or_default()
    }
}

impl FrameView {
    /// `plan.open`: shows the plan of the focused pane's folder, or closes it.
    pub(super) fn toggle_plan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.plan.open.take().is_some() || self.plan.opening.take().is_some() {
            cx.notify();
            return;
        }
        let Some(pane) = self.focused_box() else {
            return;
        };
        let cwd = PathBuf::from(self.cwd_of(&pane.terminal));
        self.plan.serial += 1;
        let id = self.plan.serial;
        self.plan.opening = Some(id);
        let runs = self.plan.runs();
        let task = cx.background_spawn(async move {
            let root = find_root(&cwd)?;
            let loaded = load(&root, &runs, None);
            Some((root, loaded))
        });
        cx.spawn_in(window, async move |this, cx| {
            let found = task.await;
            let _ = this.update_in(cx, |frame, _, cx| frame.plan_opened(id, found, cx));
        })
        .detach();
    }

    fn plan_opened(&mut self, id: u64, found: Option<(PathBuf, Loaded)>, cx: &mut Context<Self>) {
        if self.plan.opening != Some(id) {
            return;
        }
        self.plan.opening = None;
        let Some((root, loaded)) = found else {
            return;
        };
        let theme = self.theme;
        let view = cx.new(|_| PlanView { loaded, theme });
        let sub = cx.subscribe(&view, move |this, _, PlanEvent::Pick(i), cx| {
            this.plan_picked(id, *i, cx)
        });
        self.plan.open = Some(Mount {
            view,
            root,
            id,
            pick: None,
            _follow: None,
            _pick: sub,
        });
        self.plan_follow(id, cx);
        cx.notify();
    }

    fn plan_picked(&mut self, id: u64, pick: usize, cx: &mut Context<Self>) {
        if let Some(mount) = self.plan.open.as_mut().filter(|m| m.id == id) {
            mount.pick = Some(pick);
        }
        self.plan_follow(id, cx);
        self.plan_reload(id, cx);
    }

    /// Watches the shown plan file and the run files; a change reloads.
    fn plan_follow(&mut self, id: u64, cx: &mut Context<Self>) {
        let runs = self.plan.runs();
        let Some(mount) = self.plan.open.as_mut().filter(|m| m.id == id) else {
            return;
        };
        let loaded = mount.view.read(cx).loaded.clone();
        let name = loaded.picked.and_then(|i| loaded.files.get(i).cloned());
        let Some(name) = name else {
            mount._follow = None;
            return;
        };
        let plan = mount.root.join("odd/tasks").join(name);
        let (tx, mut changes) = futures::channel::mpsc::unbounded();
        mount._follow = Some(follow(&plan, &runs, LOOK, move || {
            let _ = tx.unbounded_send(());
        }));
        cx.spawn(async move |this, cx| {
            while changes.next().await.is_some() {
                if this
                    .update(cx, |frame, cx| frame.plan_reload(id, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    fn plan_reload(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(mount) = self.plan.open.as_ref().filter(|m| m.id == id) else {
            return;
        };
        let (root, pick) = (mount.root.clone(), mount.pick);
        let runs = self.plan.runs();
        let task = cx.background_spawn(async move { load(&root, &runs, pick) });
        cx.spawn(async move |this, cx| {
            let loaded = task.await;
            let _ = this.update(cx, |frame, cx| {
                if let Some(mount) = frame.plan.open.as_ref().filter(|m| m.id == id) {
                    mount.view.update(cx, |view, cx| {
                        view.loaded = loaded;
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    /// Where run files are read, instead of core's state directory.
    pub fn set_plan_runs_dir(&mut self, dir: PathBuf) {
        self.plan.runs = Some(dir);
    }

    /// What the open plan view shows, for tests.
    pub fn plan_loaded(&self, cx: &gpui::App) -> Option<Loaded> {
        Some(self.plan.open.as_ref()?.view.read(cx).loaded.clone())
    }
}
