//! The terminal view in an off-screen window. A runner of its own, because GPUI's
//! Mac platform needs the main thread (see `visual.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;

    use aval_desktop::features::terminal::pane::Pane;
    use aval_desktop::features::terminal::screen::Size;
    use aval_desktop::features::terminal::view::TerminalView;
    use aval_desktop::features::terminal::wire::Wired;
    use aval_desktop_core::settings::Theme;
    use aval_desktop_protocol::events::Event;
    use aval_desktop_protocol::types::TerminalState;
    use gpui::{AppContext, AssetSource, Entity, VisualTestAppContext, WindowHandle, px, size};

    struct NoAssets;
    impl AssetSource for NoAssets {
        fn load(&self, _: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
            Ok(None)
        }
        fn list(&self, _: &str) -> gpui::Result<Vec<gpui::SharedString>> {
            Ok(Vec::new())
        }
    }

    fn alive() -> Event {
        let json = r#"{"op":"state","pane":"t1.pane","state":"alive"}"#;
        Event::ModelChanged {
            change: Box::new(serde_json::from_str(json).unwrap()),
        }
    }

    fn output(seq: u64, data: &[u8]) -> Event {
        Event::TerminalOutput {
            terminal: "t1".into(),
            data: data.to_vec(),
            seq,
        }
    }

    type Opened = (
        VisualTestAppContext,
        WindowHandle<TerminalView>,
        Entity<TerminalView>,
        std::sync::mpsc::Receiver<Vec<u8>>,
    );

    fn open() -> Opened {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(NoAssets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        let (wired, input) = Wired::local(Pane::new("t1", Size { cols: 20, rows: 4 }));
        let mut entity = None;
        let window = cx
            .open_offscreen_window(size(px(400.), px(120.)), |window, cx| {
                let view = cx.new(|cx| TerminalView::new(wired, Theme::Dark, 13, cx));
                let handle = view.read(cx).focus_handle();
                window.focus(&handle, cx);
                entity = Some(view.clone());
                view
            })
            .unwrap();
        cx.run_until_parked();
        (cx, window, entity.unwrap(), input)
    }

    /// Keys typed in the focused view reach the wire as the bytes a shell expects.
    pub fn keys_reach_the_wire() {
        let (mut cx, window, _view, input) = open();
        cx.simulate_keystrokes(window.into(), "a enter");
        cx.run_until_parked();
        let got: Vec<Vec<u8>> = input.try_iter().collect();
        assert_eq!(got, [b"a".to_vec(), b"\r".to_vec()]);
    }

    /// The arrows follow the screen's application cursor mode.
    pub fn arrows_follow_the_cursor_mode() {
        let (mut cx, window, view, input) = open();
        cx.simulate_keystrokes(window.into(), "up");
        view.read_with(&cx, |v, _| v.wired.apply(&output(0, b"\x1b[?1h"), &|| {}));
        cx.simulate_keystrokes(window.into(), "up");
        let got: Vec<Vec<u8>> = input.try_iter().collect();
        assert_eq!(got, [b"\x1b[A".to_vec(), b"\x1bOA".to_vec()]);
    }

    /// A flood wakes once until a paint takes the flag; the paint shows the rows.
    pub fn one_wake_per_frame_and_the_rows_are_shaped() {
        let (mut cx, window, view, _input) = open();
        let wakes = Rc::new(Cell::new(0));
        let apply = |seq: u64, data: &[u8], cx: &VisualTestAppContext| {
            let wakes = wakes.clone();
            view.read_with(cx, |v, _| {
                v.wired
                    .apply(&output(seq, data), &move || wakes.set(wakes.get() + 1))
            });
        };
        for i in 0..500 {
            apply(i, b"x", &cx);
        }
        assert_eq!(wakes.get(), 1, "a flood is one wake");
        cx.update_window(window.into(), |_, window, _| window.refresh())
            .unwrap();
        cx.run_until_parked();
        let rows = view.read_with(&cx, |v, _| v.shown_rows().to_vec());
        // The view resized the screen to its window: wider than the 20 columns it started with.
        assert!(rows[0].starts_with("xxxxxxxxxxxxxxxxxxxxxxx"), "{rows:?}");
        apply(500, b"\r\nhi", &cx);
        assert_eq!(wakes.get(), 2, "a paint re-arms the wake");
        cx.update_window(window.into(), |_, window, _| window.refresh())
            .unwrap();
        cx.run_until_parked();
        let rows = view.read_with(&cx, |v, _| v.shown_rows().to_vec());
        assert!(rows.iter().any(|r| r.trim_end() == "hi"), "{rows:?}");
    }

    /// The view tells core its grid once, and again after `restoring` to `alive`.
    pub fn the_grid_goes_to_core_once_and_again_after_a_restart() {
        let (mut cx, window, view, _input) = open();
        let repaint = |cx: &mut VisualTestAppContext| {
            cx.update_window(window.into(), |_, window, _| window.refresh())
                .unwrap();
            cx.run_until_parked();
        };
        let first = view
            .read_with(&cx, |v, _| v.wired.take_size())
            .expect("the first paint reports the grid");
        assert!(
            first.cols() > 20,
            "wider than the 20 columns it started with"
        );
        repaint(&mut cx);
        assert_eq!(view.read_with(&cx, |v, _| v.wired.take_size()), None);
        view.read_with(&cx, |v, _| {
            v.wired
                .pane
                .lock()
                .unwrap()
                .set_state(TerminalState::Restoring);
            v.wired.apply(&alive(), &|| {});
        });
        repaint(&mut cx);
        assert_eq!(view.read_with(&cx, |v, _| v.wired.take_size()), Some(first));
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    {
        let cases: [(&str, fn()); 4] = [
            ("keys_reach_the_wire", cases::keys_reach_the_wire),
            (
                "arrows_follow_the_cursor_mode",
                cases::arrows_follow_the_cursor_mode,
            ),
            (
                "one_wake_per_frame_and_the_rows_are_shaped",
                cases::one_wake_per_frame_and_the_rows_are_shaped,
            ),
            (
                "the_grid_goes_to_core_once_and_again_after_a_restart",
                cases::the_grid_goes_to_core_once_and_again_after_a_restart,
            ),
        ];
        let mut failed = 0;
        for (name, case) in cases {
            if std::panic::catch_unwind(case).is_ok() {
                println!("test {name} ... ok");
            } else {
                failed += 1;
                println!("test {name} ... FAILED");
            }
        }
        println!("\nterminal_view: {} passed; {failed} failed", 4 - failed);
        if failed > 0 {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "macos"))]
    println!("terminal_view: skipped, GPUI windows run on macOS only");
}
