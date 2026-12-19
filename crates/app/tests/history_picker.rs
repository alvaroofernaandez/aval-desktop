//! The picker in an off-screen window: typing filters, rename and delete go
//! through their steps, and the delete question starts on "Cancelar". A runner
//! of its own, because GPUI's Mac platform needs the main thread (see `visual.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use aval_desktop::features::history::picker::{PickerEvent, PickerView};
    use aval_desktop_core::history::Record;
    use aval_desktop_core::history::picker::{Button, Mode};
    use aval_desktop_core::settings::Theme;
    use gpui::{
        AppContext, AssetSource, Entity, Focusable, VisualTestAppContext, WindowHandle, px, size,
    };

    struct NoAssets;
    impl AssetSource for NoAssets {
        fn load(&self, _: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
            Ok(None)
        }
        fn list(&self, _: &str) -> gpui::Result<Vec<gpui::SharedString>> {
            Ok(Vec::new())
        }
    }

    type Events = Rc<RefCell<Vec<PickerEvent>>>;
    type Opened = (
        VisualTestAppContext,
        WindowHandle<PickerView>,
        Entity<PickerView>,
        Events,
    );

    fn record(id: &str, agent: &str, title: &str, last: i64) -> Record {
        Record {
            id: id.into(),
            agent: agent.into(),
            project: "/w/aval".into(),
            title: title.into(),
            prompt: title.into(),
            last,
            ..Record::default()
        }
    }

    fn open() -> Opened {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(NoAssets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        let rows = vec![
            record("a", "claude", "arreglar el login", 300),
            record("b", "codex", "migrar la base", 200),
            record("c", "opencode", "pasar el blog", 100),
        ];
        let events: Events = Rc::default();
        let mut entity = None;
        let window = cx
            .open_offscreen_window(size(px(1280.), px(820.)), |window, cx| {
                let view =
                    cx.new(|cx| PickerView::new(rows, "/w/aval", (1_000, 0), Theme::Dark, cx));
                let handle = view.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
                entity = Some(view.clone());
                view
            })
            .unwrap();
        let view = entity.unwrap();
        let sink = events.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, ev: &PickerEvent, _| {
                sink.borrow_mut().push(ev.clone())
            })
            .detach();
        });
        cx.run_until_parked();
        (cx, window, view, events)
    }

    fn keys(o: &mut Opened, keystrokes: &str) {
        o.0.simulate_keystrokes(o.1.into(), keystrokes);
        o.0.run_until_parked();
    }

    fn mode(o: &Opened) -> Mode {
        o.2.read_with(&o.0, |v, _| v.state.mode.clone())
    }

    /// Enter resumes the selected row; typing narrows to the matching one.
    pub fn enter_resumes_and_typing_filters() {
        let mut o = open();
        keys(&mut o, "enter");
        assert!(matches!(&o.3.borrow()[0], PickerEvent::Resume(r) if r.id == "a"));
        keys(&mut o, "m i g r a r");
        keys(&mut o, "enter");
        assert!(matches!(&o.3.borrow()[1], PickerEvent::Resume(r) if r.id == "b"));
    }

    /// Escape closes; a search that finds nothing sends no resume on Enter.
    pub fn escape_closes_and_nothing_found_resumes_nothing() {
        let mut o = open();
        keys(&mut o, "z z z z");
        keys(&mut o, "enter");
        assert!(matches!(&o.3.borrow()[..], [PickerEvent::NewWith(q)] if q == "zzzz"));
        keys(&mut o, "escape");
        assert_eq!(o.3.borrow().last(), Some(&PickerEvent::Close));
    }

    /// The delete question opens on Cancel; Enter there deletes nothing.
    pub fn delete_asks_with_the_focus_on_cancel() {
        let mut o = open();
        o.2.update(&mut o.0, |v, cx| {
            let r = record("a", "claude", "arreglar el login", 300);
            v.state.ask_delete(&r);
            cx.notify();
        });
        o.0.run_until_parked();
        assert!(matches!(
            mode(&o),
            Mode::Delete {
                focus: Button::Cancel,
                ..
            }
        ));
        keys(&mut o, "enter");
        assert!(o.3.borrow().is_empty());
        assert_eq!(mode(&o), Mode::List);
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    {
        let cases: &[(&str, fn())] = &[
            (
                "enter_resumes_and_typing_filters",
                cases::enter_resumes_and_typing_filters,
            ),
            (
                "escape_closes_and_nothing_found_resumes_nothing",
                cases::escape_closes_and_nothing_found_resumes_nothing,
            ),
            (
                "delete_asks_with_the_focus_on_cancel",
                cases::delete_asks_with_the_focus_on_cancel,
            ),
        ];
        let mut failed = 0;
        for &(name, case) in cases {
            if std::panic::catch_unwind(case).is_ok() {
                println!("test {name} ... ok");
            } else {
                failed += 1;
                println!("test {name} ... FAILED");
            }
        }
        println!(
            "\nhistory_picker: {} passed; {failed} failed",
            cases.len() - failed
        );
        if failed > 0 {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "macos"))]
    println!("history_picker: skipped, GPUI windows run on macOS only");
}
