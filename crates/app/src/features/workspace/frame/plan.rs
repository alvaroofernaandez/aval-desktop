//! The plan view beside the panes (#11): `plan.open` shows the plan of the
//! focused pane's folder and keeps it current while it is open. The plan file
//! is only read.

use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::StreamExt;
use gpui::{AppContext, Context, Div, Entity, Subscription, Window, div, prelude::*, px};

use super::FrameView;
use crate::features::plan::load::{Loaded, find_root, load, load_runs};
use crate::features::plan::view::{PlanEvent, PlanView, WIDTH};
use aval_desktop_protocol::path::runs_dir;
use aval_desktop_protocol::runs::{Follow, Run, RunInfo, follow};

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
    /// Core's `runs.ls`, kept by `run.changed`; `None` for a core without it,
    /// and the run files are read.
    core_runs: Option<Vec<RunInfo>>,
}

/// Where a load takes its runs from; owned, to cross to the background executor.
enum Source {
    Disk(PathBuf),
    Core(Vec<Run>),
}

impl Source {
    fn load(self, root: &Path, pick: Option<usize>) -> Loaded {
        match self {
            Source::Disk(dir) => load(root, &dir, pick),
            Source::Core(runs) => load_runs(root, runs, pick),
        }
    }
}

impl Slot {
    /// The panel to draw beside the panes.
    pub(super) fn panel(&self) -> Option<Div> {
        let view = self.open.as_ref()?.view.clone();
        Some(div().w(px(WIDTH)).h_full().flex_none().child(view))
    }
}

impl Slot {
    fn source(&self) -> Source {
        match &self.core_runs {
            Some(runs) => Source::Core(runs.iter().cloned().map(Run::from).collect()),
            None => Source::Disk(self.runs()),
        }
    }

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
        let pane = self.focused_box();
        let cwd = pane.map(|p| PathBuf::from(self.cwd_of(&p.terminal)));
        self.toggle_plan_of(cwd, window, cx);
    }

    /// Shows the plan of `cwd`, or that it has none; closes the open one.
    pub(super) fn toggle_plan_of(
        &mut self,
        cwd: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.plan.open.take().is_some() || self.plan.opening.take().is_some() {
            cx.notify();
            return;
        }
        let Some(cwd) = cwd else {
            return;
        };
        self.plan.serial += 1;
        let id = self.plan.serial;
        self.plan.opening = Some(id);
        let source = self.plan.source();
        let task = cx.background_spawn(async move {
            let root = find_root(&cwd).unwrap_or(cwd);
            let loaded = source.load(&root, None);
            (root, loaded)
        });
        cx.spawn_in(window, async move |this, cx| {
            let found = task.await;
            let _ = this.update_in(cx, |frame, _, cx| frame.plan_opened(id, found, cx));
        })
        .detach();
    }

    fn plan_opened(&mut self, id: u64, (root, loaded): (PathBuf, Loaded), cx: &mut Context<Self>) {
        if self.plan.opening != Some(id) {
            return;
        }
        self.plan.opening = None;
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
        let source = self.plan.source();
        let task = cx.background_spawn(async move { source.load(&root, pick) });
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

    /// `runs.ls` from core: from now on the plan reads runs from core; `None`
    /// (a core without it) hands the plan back to the run files.
    pub fn on_runs(&mut self, runs: Option<Vec<RunInfo>>, cx: &mut Context<Self>) {
        self.plan.core_runs = runs;
        self.plan_reload_open(cx);
    }

    /// A `run.changed`: the run is added, replaced, or dropped when `removed`.
    pub fn on_run_changed(&mut self, run: RunInfo, removed: bool, cx: &mut Context<Self>) {
        // Before `runs.ls` there is nothing to change: the files are read.
        let Some(runs) = self.plan.core_runs.as_mut() else {
            return;
        };
        let at = runs.iter().position(|r| r.id == run.id);
        match (at, removed) {
            (Some(i), true) => {
                runs.remove(i);
            }
            (Some(i), false) => runs[i] = run,
            (None, false) => runs.push(run),
            (None, true) => return,
        }
        self.plan_reload_open(cx);
    }

    fn plan_reload_open(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.plan.open.as_ref().map(|m| m.id) {
            self.plan_reload(id, cx);
        }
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
