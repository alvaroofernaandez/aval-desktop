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
    use aval_desktop::theme::motion::{Clock, Prefs};
    use aval_desktop_core::settings::Theme;
    use aval_desktop_core::settings::{Motion, ReduceMotion};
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
        open_with(true, Motion::default())
    }

    fn open_with(focused: bool, motion: Motion) -> Opened {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(NoAssets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        cx.update(|cx| Prefs::apply(&motion, cx));
        let (wired, input) = Wired::local(Pane::new("t1", Size { cols: 20, rows: 4 }));
        let mut entity = None;
        let window = cx
            .open_offscreen_window(size(px(400.), px(120.)), |window, cx| {
                let view = cx.new(|cx| TerminalView::new(wired, Theme::Dark, 13, cx));
                let handle = view.read(cx).focus_handle();
                if focused {
                    window.focus(&handle, cx);
                }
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

    fn repaint(cx: &mut VisualTestAppContext, window: WindowHandle<TerminalView>) {
        cx.update_window(window.into(), |_, window, _| window.refresh())
            .unwrap();
        cx.run_until_parked();
    }

    fn feed(view: &Entity<TerminalView>, cx: &VisualTestAppContext, data: &[u8]) {
        view.read_with(cx, |v, _| v.wired.apply(&output(0, data), &|| {}));
    }

    /// Dragging selects the cells from the press to the pointer, both ends in.
    pub fn a_drag_selects_and_a_double_click_takes_a_word() {
        let (mut cx, window, view, _input) = open();
        feed(&view, &cx, b"hello big world");
        repaint(&mut cx, window);
        let at = |col| view.read_with(&cx, |v, _| v.cell_point(0, col)).unwrap();
        let (p0, p4, p7) = (at(0), at(4), at(7));
        let none = gpui::Modifiers::default();
        assert_eq!(view.read_with(&cx, |v, _| v.selected_text()), None);
        cx.simulate_mouse_down(window.into(), p0, gpui::MouseButton::Left, none);
        cx.simulate_mouse_move(window.into(), p4, gpui::MouseButton::Left, none);
        cx.simulate_mouse_up(window.into(), p4, gpui::MouseButton::Left, none);
        let got = view.read_with(&cx, |v, _| v.selected_text());
        assert_eq!(got.as_deref(), Some("hello"));
        // A double click on "big".
        cx.simulate_event(
            window.into(),
            gpui::MouseDownEvent {
                position: p7,
                modifiers: none,
                button: gpui::MouseButton::Left,
                click_count: 2,
                first_mouse: false,
            },
        );
        let got = view.read_with(&cx, |v, _| v.selected_text());
        assert_eq!(got.as_deref(), Some("big"));
        // Typing drops the selection.
        cx.simulate_keystrokes(window.into(), "a");
        assert_eq!(view.read_with(&cx, |v, _| v.selected_text()), None);
    }

    /// A paste is one chunk, bracketed only after the program turned mode 2004 on.
    pub fn a_paste_is_bracketed_only_when_asked() {
        let (mut cx, window, view, input) = open();
        view.update(&mut cx, |v, cx| v.paste_text("ls\npwd", cx));
        feed(&view, &cx, b"\x1b[?2004h");
        view.update(&mut cx, |v, cx| v.paste_text("ls\npwd", cx));
        let _ = window;
        let got: Vec<Vec<u8>> = input.try_iter().collect();
        assert_eq!(
            got,
            [b"ls\rpwd".to_vec(), b"\x1b[200~ls\npwd\x1b[201~".to_vec()]
        );
    }

    /// The find bar takes the keys, finds, and gives them back on Escape.
    pub fn the_find_bar_takes_keys_and_escape_gives_them_back() {
        let (mut cx, window, view, input) = open();
        feed(&view, &cx, b"one error\r\ntwo\r\nanother ERROR");
        repaint(&mut cx, window);
        view.update(&mut cx, |v, cx| v.open_find(cx));
        cx.simulate_keystrokes(window.into(), "e r r o r");
        assert_eq!(
            view.read_with(&cx, |v, _| v.find_query().map(str::to_owned))
                .as_deref(),
            Some("error")
        );
        assert_eq!(input.try_iter().count(), 0, "nothing reaches the shell");
        cx.simulate_keystrokes(window.into(), "enter shift-enter backspace");
        assert_eq!(
            view.read_with(&cx, |v, _| v.find_query().map(str::to_owned))
                .as_deref(),
            Some("erro")
        );
        cx.simulate_keystrokes(window.into(), "escape");
        assert!(!view.read_with(&cx, |v, _| v.find_open()));
        cx.simulate_keystrokes(window.into(), "a");
        let got: Vec<Vec<u8>> = input.try_iter().collect();
        assert_eq!(got, [b"a".to_vec()], "focus is back on the shell");
    }

    /// The pointer over a `path:line` marks the link; one to a missing file
    /// is marked as missing, and a plain click on it still selects.
    pub fn a_link_under_the_pointer_is_marked_found_or_missing() {
        use aval_desktop::features::terminal::links::Ctx;
        use aval_desktop_core::terminal::links::Found;
        let (mut cx, window, view, _input) = open();
        let ctx = Ctx {
            cwd: "/".into(),
            root: "/".into(),
            home: None,
        };
        view.update(&mut cx, |v, _| v.set_links(ctx));
        feed(&view, &cx, b"at /etc/hosts:1 and /no/such/file.rs:2");
        repaint(&mut cx, window);
        let at = |col| view.read_with(&cx, |v, _| v.cell_point(0, col)).unwrap();
        let (p5, p17, p25, p28) = (at(5), at(17), at(25), at(28));
        let none = gpui::Modifiers::default();
        cx.simulate_mouse_move(window.into(), p5, None, none);
        let found = view.read_with(&cx, |v, _| v.hovered_link().map(|h| h.found.clone()));
        assert!(matches!(found, Some(Found::At(_))), "{found:?}");
        cx.simulate_mouse_move(window.into(), p25, None, none);
        let found = view.read_with(&cx, |v, _| v.hovered_link().map(|h| h.found.clone()));
        assert_eq!(found, Some(Found::Missing));
        cx.simulate_mouse_move(window.into(), p17, None, none);
        assert!(view.read_with(&cx, |v, _| v.hovered_link().is_none()));
        // A click without Cmd selects: it never opens.
        cx.simulate_mouse_down(window.into(), p25, gpui::MouseButton::Left, none);
        cx.simulate_mouse_move(window.into(), p28, gpui::MouseButton::Left, none);
        cx.simulate_mouse_up(window.into(), p28, gpui::MouseButton::Left, none);
        assert!(view.read_with(&cx, |v, _| v.selected_text()).is_some());
    }

    /// A bare `p` is always the shell's. The pin action pins the hovered link,
    /// else the selected line.
    pub fn p_is_typed_and_the_pin_action_pins_a_link_or_a_selection() {
        use aval_desktop::features::terminal::links::Ctx;
        use aval_desktop::features::terminal::view::TerminalEvent;
        use aval_desktop_core::panels::{Pin, PinKind};
        let (mut cx, window, view, input) = open();
        let ctx = Ctx {
            cwd: "/".into(),
            root: "/".into(),
            home: None,
        };
        view.update(&mut cx, |v, _| v.set_links(ctx));
        let pins = Rc::new(std::cell::RefCell::new(Vec::<Pin>::new()));
        let sink = pins.clone();
        let _sub = cx.update(|app| {
            app.subscribe(&view, move |_, ev: &TerminalEvent, _| {
                if let TerminalEvent::Pin(p) = ev {
                    sink.borrow_mut().push(p.clone());
                }
            })
        });
        feed(&view, &cx, b"at /etc/hosts:1 and /no/such/file.rs:2");
        repaint(&mut cx, window);
        let at = |col| view.read_with(&cx, |v, _| v.cell_point(0, col)).unwrap();
        let (p0, p5, p17, p25, p28) = (at(0), at(5), at(17), at(25), at(28));
        let none = gpui::Modifiers::default();
        let pin = |cx: &mut VisualTestAppContext| view.update(cx, |v, cx| v.pin(cx));
        let typed = || vec![b"p".to_vec()];
        // Over a link, `p` is typed.
        cx.simulate_mouse_move(window.into(), p5, None, none);
        cx.simulate_keystrokes(window.into(), "p");
        assert!(pins.borrow().is_empty());
        assert_eq!(input.try_iter().collect::<Vec<_>>(), typed());
        // The action pins the hovered link.
        cx.simulate_mouse_move(window.into(), p5, None, none);
        pin(&mut cx);
        {
            let got = pins.borrow();
            assert_eq!(got.len(), 1);
            assert_eq!(got[0].kind, PinKind::Link);
            assert_eq!(got[0].label, "/etc/hosts:1");
            assert_eq!(got[0].path.as_deref(), Some("/etc/hosts"));
        }
        // Over a missing file or nothing, the action does nothing.
        cx.simulate_mouse_move(window.into(), p25, None, none);
        pin(&mut cx);
        cx.simulate_mouse_move(window.into(), p17, None, none);
        pin(&mut cx);
        assert_eq!(pins.borrow().len(), 1);
        // With a selection, `p` is typed (and drops the selection).
        cx.simulate_mouse_down(window.into(), p0, gpui::MouseButton::Left, none);
        cx.simulate_mouse_move(window.into(), p28, gpui::MouseButton::Left, none);
        cx.simulate_mouse_up(window.into(), p28, gpui::MouseButton::Left, none);
        cx.simulate_keystrokes(window.into(), "p");
        assert_eq!(pins.borrow().len(), 1);
        assert_eq!(input.try_iter().collect::<Vec<_>>(), typed());
        // The action pins the selected line.
        cx.simulate_mouse_down(window.into(), p0, gpui::MouseButton::Left, none);
        cx.simulate_mouse_move(window.into(), p28, gpui::MouseButton::Left, none);
        cx.simulate_mouse_up(window.into(), p28, gpui::MouseButton::Left, none);
        pin(&mut cx);
        let got = pins.borrow();
        assert_eq!(got.len(), 2);
        assert_eq!(got[1].kind, PinKind::Line);
        assert!(got[1].label.starts_with("at /etc/hosts:1"));
    }

    /// A zoom changes the cells, and the next paint tells core the new grid.
    pub fn a_zoom_sends_the_new_grid() {
        let (mut cx, window, view, _input) = open();
        let first = view.read_with(&cx, |v, _| v.wired.take_size()).unwrap();
        view.update(&mut cx, |v, cx| v.set_font_size(20, cx));
        repaint(&mut cx, window);
        let bigger = view.read_with(&cx, |v, _| v.wired.take_size()).unwrap();
        assert!(
            bigger.cols() < first.cols() && bigger.rows() < first.rows(),
            "{bigger:?} {first:?}"
        );
        assert_eq!(view.read_with(&cx, |v, _| v.font_size()), 20);
    }

    /// The cursor blink asks the shared clock for frames only while it can be seen to blink:
    /// a focused terminal with the setting on. Anything else costs no timer (#25).
    pub fn the_caret_holds_the_clock_only_while_it_blinks() {
        let running = |focused: bool, blink: bool| {
            let motion = Motion {
                cursor_blink: blink,
                // The OS reduce-motion flag differs between machines (CI runners set it); pin it.
                reduce: ReduceMotion::Never,
                ..Motion::default()
            };
            let (mut cx, window, _view, _input) = open_with(focused, motion);
            repaint(&mut cx, window);
            cx.update(|cx| Clock::running(cx))
        };
        assert!(!running(false, true), "an unfocused terminal stays still");
        assert!(!running(true, false), "cursor_blink off is a solid cursor");
        assert!(running(true, true), "a focused blinking cursor ticks");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    {
        let cases: [(&str, fn()); 11] = [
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
            (
                "a_drag_selects_and_a_double_click_takes_a_word",
                cases::a_drag_selects_and_a_double_click_takes_a_word,
            ),
            (
                "a_paste_is_bracketed_only_when_asked",
                cases::a_paste_is_bracketed_only_when_asked,
            ),
            (
                "the_find_bar_takes_keys_and_escape_gives_them_back",
                cases::the_find_bar_takes_keys_and_escape_gives_them_back,
            ),
            (
                "a_link_under_the_pointer_is_marked_found_or_missing",
                cases::a_link_under_the_pointer_is_marked_found_or_missing,
            ),
            (
                "p_is_typed_and_the_pin_action_pins_a_link_or_a_selection",
                cases::p_is_typed_and_the_pin_action_pins_a_link_or_a_selection,
            ),
            (
                "a_zoom_sends_the_new_grid",
                cases::a_zoom_sends_the_new_grid,
            ),
            (
                "the_caret_holds_the_clock_only_while_it_blinks",
                cases::the_caret_holds_the_clock_only_while_it_blinks,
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
        println!("\nterminal_view: {} passed; {failed} failed", 11 - failed);
        if failed > 0 {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "macos"))]
    println!("terminal_view: skipped, GPUI windows run on macOS only");
}
