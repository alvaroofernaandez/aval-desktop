//! The dialog view in an off-screen window: keys reach the model and its
//! outcomes come out as events. A runner of its own, because GPUI's Mac
//! platform needs the main thread (see `visual.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use aval_desktop::assets::Icon;
    use aval_desktop::features::dialogs::view::{Content, DialogEvent, DialogView, Safety};
    use aval_desktop_core::dialogs::{Button, Phase, Request, Role, Target};
    use aval_desktop_core::settings::Theme;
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

    fn request(id: &str, destructive: bool, opener: &str) -> Request {
        Request {
            id: id.into(),
            destructive,
            fields: 0,
            buttons: vec![
                Button {
                    id: "cancel".into(),
                    role: Role::Cancel,
                },
                Button {
                    id: "go".into(),
                    role: Role::Primary,
                },
            ],
            opener: opener.into(),
            phase: Phase::Confirm,
        }
    }

    fn content() -> Content {
        Content {
            icon: Icon::Trash2,
            title: "title".into(),
            subtitle: "subtitle".into(),
            origin: None,
            does: vec!["command".into()],
            data: Vec::new(),
            safety: Safety::Irreversible("safety".into()),
            labels: vec!["no".into(), "yes".into()],
        }
    }

    type Opened = (
        VisualTestAppContext,
        WindowHandle<DialogView>,
        Entity<DialogView>,
        Rc<RefCell<Vec<String>>>,
    );

    fn open(destructive: bool) -> Opened {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(NoAssets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        let mut entity = None;
        let window = cx
            .open_offscreen_window(size(px(520.), px(400.)), |_, cx| {
                let view = cx.new(|cx| {
                    DialogView::new(
                        request("a", destructive, "opener-a"),
                        content(),
                        Theme::Dark,
                        cx,
                    )
                });
                entity = Some(view.clone());
                view
            })
            .unwrap();
        let events = Rc::new(RefCell::new(Vec::new()));
        let seen = events.clone();
        let view = entity.unwrap();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, event: &DialogEvent, _| {
                seen.borrow_mut().push(match event {
                    DialogEvent::Activate(id) => format!("activate {id}"),
                    DialogEvent::Closed(opener) => format!("closed {opener}"),
                })
            })
            .detach()
        });
        cx.run_until_parked();
        (cx, window, view, events)
    }

    fn focus(cx: &VisualTestAppContext, view: &Entity<DialogView>) -> Option<Target> {
        view.read_with(cx, |v, _| v.focus().cloned())
    }

    /// A destructive dialog opens on Cancel, Enter runs nothing, Esc closes.
    pub fn a_destructive_dialog_opens_on_cancel_and_ignores_enter() {
        let (mut cx, window, view, events) = open(true);
        assert_eq!(focus(&cx, &view), Some(Target::Button("cancel".into())));
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        assert!(events.borrow().is_empty(), "{:?}", events.borrow());
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        assert_eq!(*events.borrow(), ["closed opener-a"]);
    }

    /// Tab moves a destructive dialog to its primary; then Enter runs it.
    pub fn enter_runs_a_destructive_primary_after_tab() {
        let (mut cx, window, view, events) = open(true);
        cx.simulate_keystrokes(window.into(), "tab");
        assert_eq!(focus(&cx, &view), Some(Target::Button("go".into())));
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        assert_eq!(*events.borrow(), ["activate go"]);
    }

    /// Enter runs the primary of a safe dialog; Tab and Shift+Tab stay inside.
    pub fn enter_runs_a_safe_primary_and_tab_wraps() {
        let (mut cx, window, view, events) = open(false);
        assert_eq!(focus(&cx, &view), Some(Target::Button("go".into())));
        cx.simulate_keystrokes(window.into(), "tab");
        assert_eq!(focus(&cx, &view), Some(Target::Button("cancel".into())));
        cx.simulate_keystrokes(window.into(), "shift-tab");
        assert_eq!(focus(&cx, &view), Some(Target::Button("go".into())));
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        assert_eq!(*events.borrow(), ["activate go"]);
    }

    /// A second request waits; the first Esc closes it and the second shows.
    pub fn a_second_request_shows_after_the_first_closes() {
        let (mut cx, window, view, events) = open(false);
        view.update(&mut cx, |v, cx| {
            v.request(request("b", true, "opener-b"), content(), cx)
        });
        assert_eq!(view.read_with(&cx, |v, _| v.current_id()), Some("a".into()));
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        assert_eq!(*events.borrow(), ["closed opener-a"]);
        assert_eq!(view.read_with(&cx, |v, _| v.current_id()), Some("b".into()));
        assert_eq!(focus(&cx, &view), Some(Target::Button("cancel".into())));
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    {
        let cases: [(&str, fn()); 4] = [
            (
                "a_destructive_dialog_opens_on_cancel_and_ignores_enter",
                cases::a_destructive_dialog_opens_on_cancel_and_ignores_enter,
            ),
            (
                "enter_runs_a_destructive_primary_after_tab",
                cases::enter_runs_a_destructive_primary_after_tab,
            ),
            (
                "enter_runs_a_safe_primary_and_tab_wraps",
                cases::enter_runs_a_safe_primary_and_tab_wraps,
            ),
            (
                "a_second_request_shows_after_the_first_closes",
                cases::a_second_request_shows_after_the_first_closes,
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
            "\ndialogs: {} passed; {failed} failed",
            cases.len() - failed
        );
        if failed > 0 {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "macos"))]
    println!("dialogs: skipped, GPUI windows run on macOS only");
}
