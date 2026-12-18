//! `table-10000` (#15): the agent's table panel over 10,000 in-memory rows,
//! scrolled from the first to the last. A sample is one scroll step, from the
//! call to the end of the paint of the frame that shows it. The list builds
//! only the visible rows, so the step does not grow with the table. No core,
//! no terminal.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aval_desktop::assets::Assets;
use aval_desktop::bench::Scenario;
use aval_desktop::bench::stats::Report;
use aval_desktop::features::workspace::frame::{FrameModel, FrameView};
use aval_desktop::features::workspace::link::Workspace;
use aval_desktop_core::settings::Theme;
use aval_desktop_protocol::types::UiListed;
use gpui::{
    App, AppContext, Context, Entity, IntoElement, Render, Window, canvas, div, prelude::*, px,
};
use serde_json::json;

use super::{sleep, window_options};

const ROWS: usize = 10_000;
/// Rows per scroll step: the list goes from the top to the end in `ROWS / STEP`.
const STEP: usize = 25;
const SETTLE: Duration = Duration::from_millis(5);
const GIVE_UP: Duration = Duration::from_secs(1);
/// The issue's limit (#15): one 60 Hz frame.
const LIMIT_MS: f64 = 16.7;

fn table() -> UiListed {
    let rows: Vec<_> = (0..ROWS)
        .map(|i| {
            json!([
                format!("crate::test_{i}"),
                format!("{} ms", (i * 7) % 5000),
                "pasó"
            ])
        })
        .collect();
    UiListed {
        id: "bench".into(),
        kind: "table".into(),
        rev: 1,
        payload: json!({"title": "Casos", "columns": ["Test", "Tiempo", "Estado"], "rows": rows}),
        answered: false,
    }
}

/// The frame plus a zero-size canvas painted after it: its paint callback marks
/// the end of the frame's paint, before the GPU presents it.
struct Host {
    view: Entity<FrameView>,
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
            let options = window_options()(cx);
            let opened = cx.open_window(options, move |_, cx| {
                let model = FrameModel::new(&Workspace::default(), None, None);
                let view = cx.new(|_| FrameView::new(model, Theme::Dark));
                view.update(cx, |v, cx| v.on_ui_shown(table(), cx));
                cx.new(|_| Host {
                    view,
                    painted: mark,
                })
            });
            cx.activate(true);
            cx.spawn(async move |cx| {
                let Ok(handle) = opened.await else {
                    eprintln!("bench: table window failed");
                    std::process::exit(1);
                };
                sleep(cx, Duration::from_millis(500)).await;
                let mut samples = Vec::new();
                for at in (STEP..ROWS).step_by(STEP) {
                    painted.set(None);
                    let t0 = Instant::now();
                    let _ = handle.update(cx, |host, _, cx| {
                        host.view.update(cx, |v, cx| v.table_scroll_to(at, cx));
                    });
                    while painted.get().is_none() && t0.elapsed() < GIVE_UP {
                        sleep(cx, Duration::from_millis(1)).await;
                    }
                    if let Some(end) = painted.get() {
                        samples.push((end - t0).as_secs_f64() * 1000.0);
                    }
                    sleep(cx, SETTLE).await;
                }
                let active = handle
                    .update(cx, |_, window, _| window.is_window_active())
                    .unwrap_or(false);
                let report = Report::new(Scenario::Table10000.name(), "ms", &samples).with_extra(json!({
                    "rows": ROWS,
                    "step_rows": STEP,
                    "limit_ms": LIMIT_MS,
                    "window_active": active,
                    "step_from": "UniformListScrollHandle::scroll_to_item to the end of the paint of the next frame; GPU present not included",
                }));
                cx.update(|cx| cx.quit());
                super::write(report);
            })
            .detach();
        });
}
