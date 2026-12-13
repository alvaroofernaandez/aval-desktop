//! The palette in an off-screen window: keys move, filter, run and dismiss. A
//! runner of its own, because GPUI's Mac platform needs the main thread
//! (see `visual.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use aval_desktop::features::keys::palette::{PaletteEvent, PaletteView};
    use aval_desktop_core::keys::{Category, Context, Keymap, entries};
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

    type Events = Rc<RefCell<Vec<String>>>;
    type Opened = (
        VisualTestAppContext,
        WindowHandle<PaletteView>,
        Entity<PaletteView>,
        Events,
    );

    fn open() -> Opened {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(NoAssets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        let rows = entries(
            &Keymap::load("", true),
            &Context {
                agent_in_pane: false,
                can_reopen: false,
                model: false,
            },
        );
        let events: Events = Rc::default();
        let mut entity = None;
        let window = cx
            .open_offscreen_window(size(px(1280.), px(820.)), |window, cx| {
                let view =
                    cx.new(|cx| PaletteView::new(rows, Vec::new(), Vec::new(), Theme::Dark, cx));
                let handle = view.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
                entity = Some(view.clone());
                view
            })
            .unwrap();
        let view = entity.unwrap();
        let sink = events.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, ev: &PaletteEvent, _| {
                sink.borrow_mut().push(match ev {
                    PaletteEvent::Run(id) => (*id).to_string(),
                    PaletteEvent::Dismissed => "dismissed".to_string(),
                });
            })
            .detach();
        });
        cx.run_until_parked();
        (cx, window, view, events)
    }

    fn keys(opened: &mut Opened, keystrokes: &str) {
        opened.0.simulate_keystrokes(opened.1.into(), keystrokes);
        opened.0.run_until_parked();
    }

    fn selected(opened: &Opened) -> usize {
        opened.2.read_with(&opened.0, |v, _| v.state.selected)
    }

    /// Enter runs the first action that is enabled; down then enter, the next.
    pub fn enter_runs_the_selection() {
        let mut o = open();
        keys(&mut o, "enter");
        keys(&mut o, "down enter");
        // The registry's order decides which two actions are the first enabled.
        let ctx = Context {
            agent_in_pane: false,
            can_reopen: false,
            model: false,
        };
        let rows = entries(&Keymap::load("", true), &ctx);
        let first: Vec<&str> = rows.iter().filter(|r| r.enabled).map(|r| r.id).collect();
        assert_eq!(*o.3.borrow(), first[..2]);
    }

    /// `j` and `k` move the selection while nothing is typed; typed, they are letters.
    pub fn j_and_k_move_until_something_is_typed() {
        let mut o = open();
        keys(&mut o, "j j");
        assert_eq!(selected(&o), 2);
        keys(&mut o, "k");
        assert_eq!(selected(&o), 1);
        keys(&mut o, "s j");
        let query = o.2.read_with(&o.0, |v, _| v.state.query.clone());
        assert_eq!(query, "sj");
    }

    /// A query filters and Enter runs the match.
    pub fn typing_filters_and_enter_runs() {
        let mut o = open();
        keys(&mut o, "s a l i r enter");
        assert_eq!(*o.3.borrow(), ["app.quit"]);
    }

    /// A disabled action and an empty result run nothing.
    pub fn disabled_and_empty_run_nothing() {
        let mut o = open();
        keys(&mut o, "d i v i d i r enter");
        keys(
            &mut o,
            "backspace backspace backspace backspace backspace backspace backspace",
        );
        keys(&mut o, "z z z z q q enter");
        assert!(o.3.borrow().is_empty(), "{:?}", o.3.borrow());
    }

    /// Tab moves to the next chip; Escape dismisses.
    pub fn tab_cycles_chips_and_escape_dismisses() {
        let mut o = open();
        keys(&mut o, "tab");
        let chip = o.2.read_with(&o.0, |v, _| v.state.chip);
        assert_eq!(chip, Some(Category::Panes));
        keys(&mut o, "escape");
        assert_eq!(*o.3.borrow(), ["dismissed"]);
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    {
        let cases: [(&str, fn()); 5] = [
            ("enter_runs_the_selection", cases::enter_runs_the_selection),
            (
                "j_and_k_move_until_something_is_typed",
                cases::j_and_k_move_until_something_is_typed,
            ),
            (
                "typing_filters_and_enter_runs",
                cases::typing_filters_and_enter_runs,
            ),
            (
                "disabled_and_empty_run_nothing",
                cases::disabled_and_empty_run_nothing,
            ),
            (
                "tab_cycles_chips_and_escape_dismisses",
                cases::tab_cycles_chips_and_escape_dismisses,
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
        println!(
            "\npalette: {} passed; {failed} failed",
            cases.len() - failed
        );
        if failed > 0 {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "macos"))]
    println!("palette: skipped, GPUI windows run on macOS only");
}
