//! `diff-2000` (#6): the review view over a 2,000-row diff. Two numbers: the time
//! to open it (the session loads the rows, then the first frame is painted) and,
//! as the samples, the time of each `j` from the key to the end of the paint.
//! The diff is in memory: it measures the view and the session, not git or the
//! socket. It needs no core and starts no terminal, so there is nothing to kill.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aval_desktop::assets::Assets;
use aval_desktop::bench::Scenario;
use aval_desktop::bench::stats::Report;
use aval_desktop::features::review::session::{Diff, Reply, ReviewCore, Session};
use aval_desktop::features::review::view::ReviewView;
use aval_desktop_core::review::{Comment, File, Kind, Row, Status, Target};
use aval_desktop_core::settings::Theme;
use gpui::{
    App, AppContext, Bounds, Context, Entity, Focusable, IntoElement, Keystroke, Render, Window,
    WindowBounds, WindowOptions, canvas, div, point, prelude::*, px, size,
};
use serde_json::json;

use super::sleep;

const ROWS: usize = 2000;
/// Lines moved down, one `j` each; a sample per key.
const MOVES: usize = 400;
const SETTLE: Duration = Duration::from_millis(5);
const GIVE_UP: Duration = Duration::from_secs(1);
/// The issue's limits (#6).
const OPEN_LIMIT_MS: f64 = 200.0;
const MOVE_LIMIT_MS: f64 = 16.0;

/// One file whose diff has `ROWS` rows: a header, then runs of context with a
/// change every few lines.
struct Synthetic;

fn rows() -> Vec<Row> {
    let mut rows = vec![Row {
        kind: Kind::Hunk,
        old: 0,
        new: 0,
        text: "@@ -1,1800 +1,2000 @@ fn big()".into(),
    }];
    let (mut old, mut new) = (0, 0);
    while rows.len() < ROWS {
        let n = rows.len();
        let (kind, o, nw) = match n % 10 {
            3 | 4 => {
                new += 1;
                (Kind::Add, 0, new)
            }
            7 => {
                old += 1;
                (Kind::Del, old, 0)
            }
            _ => {
                old += 1;
                new += 1;
                (Kind::Context, old, new)
            }
        };
        rows.push(Row {
            kind,
            old: o,
            new: nw,
            text: format!("    let value_{n} = compute(input, {n}); // row {n}"),
        });
    }
    rows
}

impl ReviewCore for Synthetic {
    fn diff(&mut self, _: &str) -> Reply<Diff> {
        Ok(Diff {
            root: "/bench".into(),
            branch: "main".into(),
            files: vec![File {
                path: "src/big.rs".into(),
                old_path: None,
                status: Status::Modified,
                binary: false,
                untracked: false,
                add: 600,
                del: 200,
            }],
        })
    }
    fn rows(&mut self, _: &str, _: &str) -> Reply<Vec<Row>> {
        Ok(rows())
    }
    fn comments(&mut self, _: &str) -> Reply<Vec<Comment>> {
        Ok(Vec::new())
    }
    fn add(&mut self, _: &str, _: &Target, _: &str) -> Reply<Comment> {
        unreachable!("the bench never comments")
    }
    fn edit(&mut self, _: &str, _: &str, _: &str) -> Reply<Comment> {
        unreachable!("the bench never comments")
    }
    fn remove(&mut self, _: &str, _: &str) -> Reply<()> {
        Ok(())
    }
    fn send(&mut self, _: &str, _: &str) -> Reply<u32> {
        Ok(0)
    }
}

/// The view plus a zero-size canvas painted after it: its paint callback marks the
/// end of the frame's paint, before the GPU presents it.
struct Host {
    view: Entity<ReviewView<Synthetic>>,
    painted: Rc<Cell<Option<Instant>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let painted = self.painted.clone();
        div().size_full().child(self.view.clone()).child(
            canvas(
                |_, _, _| (),
                move |_, (), _, _| painted.set(Some(Instant::now())),
            )
            .absolute()
            .size(px(1.)),
        )
    }
}

/// The board's two panels and a body tall enough for the view's default.
fn window_options() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(40.), px(40.)),
            size(px(1040.), px(800.)),
        ))),
        // A window started from a background shell may never become key.
        inactive_frame_interval: None,
        ..WindowOptions::default()
    }
}

/// Runs the scenario and writes its report from inside the app.
pub fn run() {
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            if let Err(e) = aval_desktop::fonts::load(cx) {
                eprintln!("bench: fonts not loaded: {e}");
            }
            let painted: Rc<Cell<Option<Instant>>> = Rc::default();
            let mark = painted.clone();
            let opened_at = Instant::now();
            let options = window_options();
            let opened = cx.open_window(options, move |window, cx| {
                let mut session = Session::new(Synthetic, "/bench".into());
                session.open();
                let view = cx.new(|cx| ReviewView::new(session, Theme::Dark, cx));
                window.focus(&view.read(cx).focus_handle(cx), cx);
                cx.new(|_| Host {
                    view,
                    painted: mark,
                })
            });
            cx.activate(true);
            cx.spawn(async move |cx| {
                let Ok(handle) = opened.await else {
                    eprintln!("bench: review window failed");
                    std::process::exit(1);
                };
                let open_ms = loop {
                    if let Some(at) = painted.get() {
                        break (at - opened_at).as_secs_f64() * 1000.0;
                    }
                    sleep(cx, Duration::from_millis(1)).await;
                };
                sleep(cx, Duration::from_millis(500)).await;
                let mut samples = Vec::new();
                for _ in 0..MOVES {
                    painted.set(None);
                    let t0 = Instant::now();
                    let ks = Keystroke::parse("j").expect("static key");
                    let _ = cx.update_window(handle.into(), |_, window, cx| {
                        window.dispatch_keystroke(ks, cx);
                    });
                    while painted.get().is_none() && t0.elapsed() < GIVE_UP {
                        sleep(cx, Duration::from_millis(1)).await;
                    }
                    if let Some(at) = painted.get() {
                        samples.push((at - t0).as_secs_f64() * 1000.0);
                    }
                    sleep(cx, SETTLE).await;
                }
                let at = handle
                    .update(cx, |host, _, cx| host.view.read(cx).session().cursor())
                    .unwrap_or(0);
                let report = Report::new(Scenario::Diff2000.name(), "ms", &samples).with_extra(json!({
                    "rows": ROWS,
                    "moves": MOVES,
                    "cursor_after_moves": at,
                    "open_ms": open_ms,
                    "open_limit_ms": OPEN_LIMIT_MS,
                    "move_limit_ms": MOVE_LIMIT_MS,
                    "open_from": "before the window opens (session loads 2000 rows) to the end of the first paint; GPU present not included",
                    "move_from": "Window::dispatch_keystroke to the end of the paint of the next frame; GPU present not included",
                }));
                cx.update(|cx| cx.quit());
                super::write(report);
            })
            .detach();
        });
}
