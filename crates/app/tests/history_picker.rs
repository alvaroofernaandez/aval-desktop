//! The picker in an off-screen window: typing filters, rename and delete go
//! through their steps, and the delete question starts on "Cancelar". A runner
//! of its own, because GPUI's Mac platform needs the main thread (see `visual.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use aval_desktop::features::history::picker::{PickerEvent, PickerView};
    use aval_desktop::features::history::read::{Found, Search};
    use aval_desktop_core::history::picker::{Button, Mode};
    use aval_desktop_core::history::{Record, Store};
    use aval_desktop_core::settings::Theme;
    use gpui::{
        AppContext, AssetSource, Entity, Focusable, Modifiers, VisualTestAppContext, WindowHandle,
        point, px, size,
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

    /// What the fake core was asked: `(query, before)`.
    type Asked = Arc<Mutex<Vec<(String, Option<String>)>>>;
    type Answer = Result<Option<Found>, String>;

    /// A core that answers `answers` in order, then no rows.
    fn core(answers: Vec<Answer>) -> (Search, Asked) {
        let asked: Asked = Arc::default();
        let (a, left) = (asked.clone(), Mutex::new(answers.into_iter()));
        let search: Search = Arc::new(move |query, before| {
            a.lock()
                .unwrap()
                .push((query.into(), before.map(Into::into)));
            left.lock()
                .unwrap()
                .next()
                .unwrap_or(Ok(Some(Found::default())))
        });
        (search, asked)
    }

    fn page(rows: Vec<Record>, oldest: Option<&str>) -> Answer {
        Ok(Some(Found {
            rows,
            more: oldest.is_some(),
            oldest: oldest.map(Into::into),
        }))
    }

    fn asked(a: &Asked) -> Vec<(String, Option<String>)> {
        a.lock().unwrap().clone()
    }

    fn titles(o: &Opened) -> Vec<String> {
        o.2.read_with(&o.0, |v, _| v.titles())
    }

    fn reading(o: &Opened) -> (bool, bool) {
        o.2.read_with(&o.0, |v, _| v.reading())
    }

    /// Lets the pause after typing go by.
    fn pause(o: &mut Opened) {
        o.0.executor().advance_clock(Duration::from_millis(400));
        o.0.run_until_parked();
    }

    fn open() -> Opened {
        let rows = vec![
            record("a", "claude", "arreglar el login", 300),
            record("b", "codex", "migrar la base", 200),
            record("c", "opencode", "pasar el blog", 100),
        ];
        open_with(rows, core(Vec::new()).0)
    }

    fn open_with(records: Vec<Record>, search: Search) -> Opened {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(NoAssets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        let store = Store {
            records,
            ..Store::default()
        };
        let events: Events = Rc::default();
        let mut entity = None;
        let window = cx
            // macOS clips a window to the display, 1024 px wide on the CI runner: the clicks below
            // are for a width that fits there.
            .open_offscreen_window(size(px(1000.), px(640.)), |window, cx| {
                let view = cx.new(|cx| {
                    PickerView::new(store, search, "/w/aval", (1_000, 0), Theme::Dark, cx)
                });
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
        assert!(o.3.borrow().is_empty(), "core may still find one");
        pause(&mut o);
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

    /// The board draws the question 290 px down, its red button around (766, 435).
    pub fn the_delete_question_is_where_the_board_draws_it() {
        let mut o = open();
        o.2.update(&mut o.0, |v, cx| {
            v.state
                .ask_delete(&record("a", "claude", "arreglar el login", 300));
            cx.notify();
        });
        o.0.run_until_parked();
        let red = point(px(626.), px(435.));
        o.0.simulate_mouse_move(o.1.into(), red, None, Modifiers::default());
        o.0.simulate_click(o.1.into(), red, Modifiers::default());
        o.0.run_until_parked();
        assert_eq!(*o.3.borrow(), [PickerEvent::Delete("a".into())]);
    }

    /// The mouse over a row shows its pencil and its trash, and they work; off the row they go.
    pub fn the_mouse_over_a_row_offers_rename_and_delete() {
        let mut o = open();
        // The first row is 209..265 down; the buttons end 10 px from the row's right edge.
        let (pencil, trash) = (point(px(779.), px(237.)), point(px(809.), px(237.)));
        let over = |o: &mut Opened, at| {
            o.0.simulate_mouse_move(o.1.into(), at, None, Modifiers::default());
            o.0.run_until_parked();
        };
        over(&mut o, pencil);
        o.0.simulate_click(o.1.into(), pencil, Modifiers::default());
        o.0.run_until_parked();
        assert!(
            matches!(mode(&o), Mode::Rename { id, .. } if id == "a"),
            "got {:?}",
            o.3.borrow()
        );
        keys(&mut o, "escape");
        over(&mut o, trash);
        o.0.simulate_click(o.1.into(), trash, Modifiers::default());
        o.0.run_until_parked();
        assert!(matches!(mode(&o), Mode::Delete { id, .. } if id == "a"));
        keys(&mut o, "escape");
        over(&mut o, point(px(500.), px(150.)));
        assert_eq!(o.2.read_with(&o.0, |v, _| v.hovered()), None);
    }

    /// Opening lists what the desktop has and adds core's sessions to it.
    pub fn opening_asks_core_and_lists_both() {
        let found = vec![record("f", "claude", "de la terminal", 900)];
        let (search, a) = core(vec![page(found, None)]);
        let o = open_with(vec![record("a", "claude", "mía", 300)], search);
        assert_eq!(asked(&a), [(String::new(), None)]);
        assert_eq!(titles(&o), ["de la terminal", "mía"]);
        assert_eq!(reading(&o), (false, false));
    }

    /// Typing filters at once and asks core once, after a pause; what core matched by a
    /// later message is listed too, until the query changes again.
    pub fn typing_asks_core_once_after_a_pause() {
        let deep = Record {
            matched: true,
            ..record("d", "claude", "otra cosa", 50)
        };
        let all = vec![record("d", "claude", "otra cosa", 50)];
        let (search, a) = core(vec![page(all, None), page(vec![deep], None)]);
        let mut o = open_with(vec![record("a", "claude", "el login", 300)], search);
        keys(&mut o, "l o g");
        assert_eq!(asked(&a).len(), 1, "no search before the pause");
        assert_eq!(titles(&o), ["el login"]);
        assert!(reading(&o).0);
        pause(&mut o);
        assert_eq!(asked(&a)[1..], [("log".into(), None)]);
        assert_eq!(titles(&o), ["el login", "otra cosa"]);
        keys(&mut o, "i");
        assert_eq!(titles(&o), ["el login"], "the match was for another query");
        keys(&mut o, "left");
        pause(&mut o);
        assert_eq!(asked(&a).len(), 3, "moving the selection asks nothing");
    }

    /// An answer to an older query is dropped.
    pub fn a_late_answer_to_another_query_is_dropped() {
        let late = vec![record("z", "claude", "log viejo", 1)];
        let (search, a) = core(vec![page(Vec::new(), None), page(late, None)]);
        let mut o = open_with(Vec::new(), search);
        // The read starts and the query changes before its answer is taken.
        o.2.update(&mut o.0, |v, cx| {
            v.retry(cx);
            v.type_text("log", cx);
        });
        o.0.run_until_parked();
        assert_eq!(asked(&a).len(), 2);
        assert!(titles(&o).is_empty());
        pause(&mut o);
        assert_eq!(asked(&a).last(), Some(&("log".into(), None)));
        assert!(titles(&o).is_empty());
    }

    /// A failed read keeps the desktop's rows, says so, and Reintentar asks again.
    pub fn a_failed_read_keeps_our_rows_and_can_be_retried() {
        let found = vec![record("f", "claude", "de la terminal", 900)];
        let (search, a) = core(vec![Err("boom".into()), page(found, None)]);
        let mut o = open_with(vec![record("a", "claude", "mía", 300)], search);
        assert_eq!(titles(&o), ["mía"]);
        assert_eq!(reading(&o), (false, true));
        o.2.update(&mut o.0, |v, cx| v.retry(cx));
        o.0.run_until_parked();
        assert_eq!(asked(&a).len(), 2);
        assert_eq!(titles(&o), ["de la terminal", "mía"]);
        assert_eq!(reading(&o), (false, false));
    }

    /// A core without the method is no failure: the desktop's rows are what there is.
    pub fn an_older_core_lists_our_rows_only() {
        let (search, a) = core(vec![Ok(None)]);
        let o = open_with(vec![record("a", "claude", "mía", 300)], search);
        assert_eq!(asked(&a).len(), 1);
        assert_eq!(titles(&o), ["mía"]);
        assert_eq!(reading(&o), (false, false));
    }

    /// "Cargar anteriores" draws what is loaded, then asks core for the sessions before
    /// the last one. A failed page is asked again, not the first one.
    pub fn load_more_asks_core_for_older_sessions() {
        let rows = |ids: std::ops::Range<i64>| -> Vec<Record> {
            ids.map(|i| record(&i.to_string(), "claude", &format!("s{i}"), 900 - i))
                .collect()
        };
        let (search, a) = core(vec![
            page(rows(0..60), Some("T59")),
            Err("boom".into()),
            // Row 59 comes again: it is listed once.
            page(rows(59..70), None),
        ]);
        let mut o = open_with(Vec::new(), search);
        let more = |o: &mut Opened| {
            o.2.update(&mut o.0, |v, cx| v.load_more(cx));
            o.0.run_until_parked();
            (titles(o).len(), o.2.read_with(&o.0, |v, _| v.count()))
        };
        assert_eq!(titles(&o).len(), 50);
        assert_eq!(more(&mut o), (60, "60 de 60+".into()));
        assert_eq!(asked(&a).len(), 1, "these were loaded already");
        assert_eq!(more(&mut o), (60, "60 de 60+".into()));
        assert_eq!(reading(&o), (false, true));
        o.2.update(&mut o.0, |v, cx| v.retry(cx));
        o.0.run_until_parked();
        let older = (String::new(), Some("T59".to_string()));
        assert_eq!(asked(&a)[1..], [older.clone(), older]);
        assert_eq!(titles(&o).len(), 70);
        assert_eq!(reading(&o), (false, false));
    }

    /// The list scrolls to the selection.
    pub fn the_list_follows_the_selection() {
        let rows = (0..40)
            .map(|i| record(&i.to_string(), "claude", "s", 900 - i))
            .collect();
        let mut o = open_with(rows, core(Vec::new()).0);
        for _ in 0..30 {
            keys(&mut o, "down");
        }
        o.1.update(&mut o.0, |_, window, _| window.refresh())
            .unwrap();
        o.0.run_until_parked();
        assert!(o.2.read_with(&o.0, |v, _| v.scrolled()) > 500.);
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
            (
                "the_delete_question_is_where_the_board_draws_it",
                cases::the_delete_question_is_where_the_board_draws_it,
            ),
            (
                "the_mouse_over_a_row_offers_rename_and_delete",
                cases::the_mouse_over_a_row_offers_rename_and_delete,
            ),
            (
                "opening_asks_core_and_lists_both",
                cases::opening_asks_core_and_lists_both,
            ),
            (
                "typing_asks_core_once_after_a_pause",
                cases::typing_asks_core_once_after_a_pause,
            ),
            (
                "a_late_answer_to_another_query_is_dropped",
                cases::a_late_answer_to_another_query_is_dropped,
            ),
            (
                "a_failed_read_keeps_our_rows_and_can_be_retried",
                cases::a_failed_read_keeps_our_rows_and_can_be_retried,
            ),
            (
                "an_older_core_lists_our_rows_only",
                cases::an_older_core_lists_our_rows_only,
            ),
            (
                "load_more_asks_core_for_older_sessions",
                cases::load_more_asks_core_for_older_sessions,
            ),
            (
                "the_list_follows_the_selection",
                cases::the_list_follows_the_selection,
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
