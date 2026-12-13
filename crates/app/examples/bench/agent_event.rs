//! `agent-event` (#5): an `agent.state` event applied to the roster and shown by the
//! real agents panel, from the event to the end of the paint of the frame that shows it.
//! The issue's limit is a p95 under 50 ms.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aval_desktop::assets::Assets;
use aval_desktop::bench::Scenario;
use aval_desktop::bench::stats::Report;
use aval_desktop::features::agents::link::Tracker;
use aval_desktop::features::agents::panel::PanelView;
use aval_desktop_core::settings::Theme;
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::types::AgentInfo;
use gpui::{
    App, AppContext, Context, Entity, IntoElement, Render, Window, canvas, div, prelude::*, px,
};
use serde_json::json;

use super::{sleep, window_options};

const AGENTS: usize = 40;
const EVENTS: usize = 400;
const SETTLE: Duration = Duration::from_millis(5);
const GIVE_UP: Duration = Duration::from_secs(1);
const LIMIT_MS: f64 = 50.0;

fn roster() -> Vec<AgentInfo> {
    let states = ["working", "blocked", "done", "idle", "error"];
    let rows: Vec<_> = (0..AGENTS)
        .map(|i| {
            json!({"terminal": format!("t{i}"), "state": states[i % states.len()],
                   "since": "2026-12-10T09:00:00Z", "spend_usd": 0.5})
        })
        .collect();
    serde_json::from_value(json!(rows)).expect("static agents")
}

/// The event number `n`: terminal `n % AGENTS` goes to the next state.
fn event(n: usize) -> Event {
    let states = ["working", "blocked", "done", "idle"];
    serde_json::from_value(json!({"event": "agent.state",
        "terminal": format!("t{}", n % AGENTS), "state": states[n % states.len()],
        "from": "idle", "at": "2026-12-10T10:00:00Z", "spend_usd": 0.5}))
    .expect("static event")
}

/// The panel plus a zero-size canvas painted after it, whose paint callback marks the
/// end of the frame's paint, before the GPU presents it.
struct Host {
    panel: Entity<PanelView>,
    painted: Rc<Cell<Option<Instant>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let painted = self.painted.clone();
        div().size_full().child(self.panel.clone()).child(
            canvas(
                |_, _, _| (),
                move |_, (), _, _| painted.set(Some(Instant::now())),
            )
            .absolute()
            .size(px(1.)),
        )
    }
}

pub fn run() {
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            if let Err(e) = aval_desktop::fonts::load(cx) {
                eprintln!("bench: fonts not loaded: {e}");
            }
            let painted: Rc<Cell<Option<Instant>>> = Rc::default();
            let mark = painted.clone();
            let mut tracker = Tracker::new(&roster());
            let first = tracker.roster.clone();
            let options = window_options()(cx);
            let opened = cx.open_window(options, move |_, cx| {
                let panel = cx.new(|cx| PanelView {
                    roster: first,
                    theme: Theme::Dark,
                    now: 1_796_900_000,
                    names: Box::new(|id| id.to_string()),
                    sounds: Some(false),
                    current: None,
                    cursor: None,
                    focus: cx.focus_handle(),
                });
                cx.new(|_| Host {
                    panel,
                    painted: mark,
                })
            });
            cx.activate(true);
            cx.spawn(async move |cx| {
                let Ok(handle) = opened.await else {
                    eprintln!("bench: agent-event window failed");
                    std::process::exit(1);
                };
                sleep(cx, Duration::from_secs(1)).await;
                let mut samples = Vec::new();
                for n in 0..EVENTS {
                    painted.set(None);
                    let t0 = Instant::now();
                    if tracker.on(&event(n)) {
                        let roster = tracker.roster.clone();
                        let _ = handle.update(cx, |host, _, cx| {
                            host.panel.update(cx, |panel, cx| {
                                panel.roster = roster;
                                cx.notify();
                            });
                        });
                    }
                    while painted.get().is_none() && t0.elapsed() < GIVE_UP {
                        sleep(cx, Duration::from_millis(1)).await;
                    }
                    if let Some(at) = painted.get() {
                        samples.push((at - t0).as_secs_f64() * 1000.0);
                    }
                    sleep(cx, SETTLE).await;
                }
                let report = Report::new(Scenario::AgentEvent.name(), "ms", &samples).with_extra(json!({
                    "agents": AGENTS,
                    "events": EVENTS,
                    "limit_ms": LIMIT_MS,
                    "from": "Tracker::on, before the roster reaches the panel",
                    "to": "end of the paint of the first frame after it; GPU present not included; the link thread's socket read is not in it",
                }));
                cx.update(|cx| cx.quit());
                super::write(report);
            })
            .detach();
        });
}
