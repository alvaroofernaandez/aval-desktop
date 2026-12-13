//! `idle` (#25): process CPU while the window shows animation-capable parts
//! (a still LED and an idle dot field) and nothing animates. The shared clock
//! must not run; the mean is compared with the number in docs/bench.md.

use std::time::{Duration, Instant};

use aval_desktop::assets::Assets;
use aval_desktop::bench::Scenario;
use aval_desktop::bench::stats::{Report, cpu_percent, cpu_seconds, mean};
use aval_desktop::theme::colors::DARK;
use aval_desktop::theme::dots::dots;
use aval_desktop::theme::led::{LedSize, LedState, led};
use aval_desktop::theme::motion::{Clock, Prefs};
use aval_desktop_core::settings::Motion;
use gpui::{App, Context, IntoElement, Render, Window, div, prelude::*, px};
use serde_json::json;

use super::{sh, sleep, window_options};

const SECONDS: usize = 30;
const SETTLE: Duration = Duration::from_secs(2);

struct Still;

impl Render for Still {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(DARK.win)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(24.))
            .child(led(LedState::Done, LedSize::Lg, &DARK, false))
            .child(dots(&DARK).idle(true))
    }
}

/// Seconds of CPU the process has used, from `ps`.
fn cpu_now() -> Option<f64> {
    cpu_seconds(&sh(
        "ps",
        &["-o", "time=", "-p", &std::process::id().to_string()],
    ))
}

pub fn run() {
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            if let Err(e) = aval_desktop::fonts::load(cx) {
                eprintln!("bench: fonts not loaded: {e}");
            }
            Prefs::apply(&Motion::default(), cx);
            let options = window_options()(cx);
            let opened = cx.open_window(options, |_, cx| cx.new(|_| Still));
            cx.activate(true);
            cx.spawn(async move |cx| {
                if opened.await.is_err() {
                    eprintln!("bench: idle window failed");
                    std::process::exit(1);
                }
                sleep(cx, SETTLE).await;
                let mut samples = Vec::new();
                let mut last = (cpu_now(), Instant::now());
                for _ in 0..SECONDS {
                    sleep(cx, Duration::from_secs(1)).await;
                    let now = (cpu_now(), Instant::now());
                    if let (Some(before), Some(after)) = (last.0, now.0)
                        && let Some(pct) =
                            cpu_percent(before, after, (now.1 - last.1).as_secs_f64())
                    {
                        samples.push(pct);
                    }
                    last = now;
                }
                let clock_running = cx.update(|cx| Clock::running(cx));
                let report = Report::new(Scenario::Idle.name(), "% of one core", &samples)
                    .with_extra(json!({
                        "mean": mean(&samples),
                        "seconds": SECONDS,
                        "clock_running": clock_running,
                        "from": "`ps -o time=` of this process, once per second",
                        "to": "a LED in `done` and an idle dot field on screen, nothing animating",
                    }));
                cx.update(|cx| cx.quit());
                super::write(report);
            })
            .detach();
        });
}
