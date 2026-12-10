//! Manual check of the terminal view on a real core terminal (#4 PR 4b):
//! `cargo run -p aval-desktop --example terminal_view -- <terminal id> [--type "echo hi"]`.
//! With `--type` it types the text and Enter, waits, prints the shown rows and quits.
//! The socket comes from `XDG_RUNTIME_DIR` as in the app; point it at an isolated core.

use std::time::Duration;

use aval_desktop::features::terminal::view::TerminalView;
use aval_desktop_core::settings::Theme;
use aval_desktop_protocol::path::socket_path;
use gpui::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};

fn main() {
    let mut args = std::env::args().skip(1);
    let id = args
        .next()
        .expect("usage: terminal_view <terminal id> [--type <text>]");
    let typed = (args.next().as_deref() == Some("--type")).then(|| args.next().unwrap_or_default());
    let socket = socket_path(|k| std::env::var(k).ok()).expect("no XDG_RUNTIME_DIR or HOME");
    gpui_platform::application().run(move |cx: &mut App| {
        aval_desktop::fonts::load(cx).expect("fonts");
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(720.0), px(420.0)),
                cx,
            ))),
            ..Default::default()
        };
        let opened = cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| {
                TerminalView::open(&socket, &id, Theme::Dark, 13, cx).expect("open the terminal")
            });
            window.focus(&view.read(cx).focus_handle(), cx);
            view
        });
        cx.activate(true);
        let Some(text) = typed else { return };
        cx.spawn(async move |cx| {
            let Ok(handle) = opened.await else { return };
            cx.background_executor()
                .timer(Duration::from_millis(1500))
                .await;
            let _ = handle.update(cx, |v, _, _| {
                v.wired.send(format!("{text}\r").into_bytes());
            });
            cx.background_executor()
                .timer(Duration::from_millis(2000))
                .await;
            let rows = handle
                .update(cx, |v, _, _| v.shown_rows().to_vec())
                .unwrap_or_default();
            for row in rows.iter().filter(|r| !r.trim().is_empty()) {
                println!("{}", row.trim_end());
            }
            let _ = cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
