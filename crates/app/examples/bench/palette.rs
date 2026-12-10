//! `palette-500` (#8): one keystroke in the real palette over 500 actions, from the
//! key to the end of the paint of the frame that shows the filtered list.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aval_desktop::assets::Assets;
use aval_desktop::bench::Scenario;
use aval_desktop::bench::stats::Report;
use aval_desktop::features::keys::palette::PaletteView;
use aval_desktop::features::keys::state::Keys;
use aval_desktop_core::keys::{Context as KeysContext, Entry};
use aval_desktop_core::settings::Theme;
use gpui::{
    App, AppContext, Context, Entity, Focusable, IntoElement, Keystroke, Render, Window, canvas,
    div, prelude::*, px,
};
use serde_json::json;

use super::{sleep, window_options};

const ACTIONS: usize = 500;
/// Typed one character at a time, then erased one at a time; each press is a sample.
const QUERY: &str = "revisar";
const KEYS: [&str; 14] = [
    "r",
    "e",
    "v",
    "i",
    "s",
    "a",
    "r",
    "backspace",
    "backspace",
    "backspace",
    "backspace",
    "backspace",
    "backspace",
    "backspace",
];
const ROUNDS: usize = 30;
const SETTLE: Duration = Duration::from_millis(5);
const GIVE_UP: Duration = Duration::from_secs(1);
/// The issue's limit per keystroke (#8).
const LIMIT_MS: f64 = 16.0;

/// The registry repeated to `ACTIONS` rows; copies carry a number so names differ.
fn entries() -> Vec<Entry> {
    let base = Keys::default().entries(&KeysContext {
        agent_in_pane: true,
        can_reopen: false,
        model: false,
    });
    (0..ACTIONS)
        .map(|i| {
            let mut entry = base[i % base.len()].clone();
            if i >= base.len() {
                entry.name = format!("{} {i}", entry.name);
            }
            entry
        })
        .collect()
}

/// The palette plus a zero-size canvas painted after it: its paint callback marks the
/// end of the frame's paint, before the GPU presents it.
struct Host {
    palette: Entity<PaletteView>,
    painted: Rc<Cell<Option<Instant>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let painted = self.painted.clone();
        div().size_full().child(self.palette.clone()).child(
            canvas(
                |_, _, _| (),
                move |_, (), _, _| painted.set(Some(Instant::now())),
            )
            .absolute()
            .size(px(1.)),
        )
    }
}

/// Runs the scenario and writes its report from inside the app, as `in_window` does.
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
            let opened = cx.open_window(options, move |window, cx| {
                let palette =
                    cx.new(|cx| PaletteView::new(entries(), Vec::new(), Vec::new(), Theme::Dark, cx));
                window.focus(&palette.read(cx).focus_handle(cx), cx);
                cx.new(|_| Host {
                    palette,
                    painted: mark,
                })
            });
            cx.activate(true);
            cx.spawn(async move |cx| {
                let Ok(handle) = opened.await else {
                    eprintln!("bench: palette window failed");
                    std::process::exit(1);
                };
                sleep(cx, Duration::from_secs(1)).await;
                let mut samples = Vec::new();
                let mut typed = String::new();
                for round in 0..ROUNDS {
                    for (n, key) in KEYS.iter().enumerate() {
                        painted.set(None);
                        let t0 = Instant::now();
                        let ks = Keystroke::parse(key).expect("static key");
                        let _ = cx.update_window(handle.into(), |_, window, cx| {
                            window.dispatch_keystroke(ks, cx);
                        });
                        while painted.get().is_none() && t0.elapsed() < GIVE_UP {
                            sleep(cx, Duration::from_millis(1)).await;
                        }
                        if let Some(at) = painted.get() {
                            samples.push((at - t0).as_secs_f64() * 1000.0);
                        }
                        if round == 0 && n + 1 == QUERY.len() {
                            typed = handle
                                .update(cx, |host, _, cx| host.palette.read(cx).state.query.clone())
                                .unwrap_or_default();
                        }
                        sleep(cx, SETTLE).await;
                    }
                }
                let left = handle
                    .update(cx, |host, _, cx| host.palette.read(cx).state.query.clone())
                    .unwrap_or_default();
                let report = Report::new(Scenario::Palette500.name(), "ms", &samples).with_extra(json!({
                    "actions": ACTIONS,
                    "keys": KEYS.len() * ROUNDS,
                    "query": QUERY,
                    "query_after_typing": typed,
                    "query_after_erasing": left,
                    "limit_ms": LIMIT_MS,
                    "from": "Window::dispatch_keystroke",
                    "to": "end of the paint of the first frame after the key; GPU present not included",
                }));
                cx.update(|cx| cx.quit());
                super::write(report);
            })
            .detach();
        });
}
