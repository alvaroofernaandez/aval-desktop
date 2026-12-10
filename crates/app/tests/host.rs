//! The window hosts a dialog over its scrim and gives the focus back to the
//! element that opened it. A runner of its own, because GPUI's Mac platform
//! needs the main thread (see `visual.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::sync::Arc;

    use aval_desktop::features::workspace::frame::{FrameModel, FrameView};
    use aval_desktop::features::workspace::link::Workspace;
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

    fn open() -> (
        VisualTestAppContext,
        WindowHandle<FrameView>,
        Entity<FrameView>,
    ) {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(NoAssets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        let mut entity = None;
        let window = cx
            .open_offscreen_window(size(px(1280.), px(820.)), |_, cx| {
                let model = FrameModel::new(&Workspace::default(), None, None);
                let view = cx.new(|_| FrameView::new(model, Theme::Dark));
                entity = Some(view.clone());
                view
            })
            .unwrap();
        cx.run_until_parked();
        (cx, window, entity.unwrap())
    }

    /// Cmd+, opens Settings over the scrim; Esc closes it and the frame, which
    /// opened it, has the focus again.
    pub fn settings_opens_over_the_window_and_esc_returns_the_focus() {
        let (mut cx, window, frame) = open();
        window
            .update(&mut cx, |view, window, cx| {
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
        cx.simulate_keystrokes(window.into(), "cmd-,");
        cx.run_until_parked();
        assert!(
            frame.read_with(&cx, |v, _| v.dialog_open()),
            "Settings is hosted"
        );
        let on_frame = |cx: &mut VisualTestAppContext| {
            window
                .update(cx, |view, window, cx| {
                    view.opener_focus(cx).is_focused(window)
                })
                .unwrap()
        };
        assert!(!on_frame(&mut cx), "the dialog holds the focus");
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        assert!(
            !frame.read_with(&cx, |v, _| v.dialog_open()),
            "Esc closes it"
        );
        assert!(on_frame(&mut cx), "the opener has the focus back");
    }

    /// A dialog request is hosted over the scrim: a destructive one opens on
    /// Cancel and ignores Enter; Esc closes it and the opener has the focus.
    pub fn a_dialog_request_is_hosted_and_esc_returns_the_focus() {
        use aval_desktop::assets::Icon;
        use aval_desktop::features::dialogs::view::{Content, Safety};
        use aval_desktop_core::dialogs::{Button, Phase, Request, Role};
        let (mut cx, window, frame) = open();
        let request = Request {
            id: "drop".into(),
            destructive: true,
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
            opener: "row".into(),
            phase: Phase::Confirm,
        };
        let content = Content {
            icon: Icon::Trash2,
            title: "title".into(),
            subtitle: "subtitle".into(),
            origin: None,
            does: Vec::new(),
            data: Vec::new(),
            safety: Safety::Irreversible("safety".into()),
            labels: vec!["no".into(), "yes".into()],
        };
        window
            .update(&mut cx, |view, window, cx| {
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
                view.show_dialog(request, content, window, cx);
            })
            .unwrap();
        cx.run_until_parked();
        assert!(
            frame.read_with(&cx, |v, _| v.dialog_open()),
            "the dialog is hosted"
        );
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        assert!(
            frame.read_with(&cx, |v, _| v.dialog_open()),
            "Enter ignored"
        );
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        assert!(
            !frame.read_with(&cx, |v, _| v.dialog_open()),
            "Esc closes it"
        );
        let back = window
            .update(&mut cx, |view, window, cx| {
                view.opener_focus(cx).is_focused(window)
            })
            .unwrap();
        assert!(back, "the opener has the focus back");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    {
        let cases: [(&str, fn()); 2] = [
            (
                "settings_opens_over_the_window_and_esc_returns_the_focus",
                cases::settings_opens_over_the_window_and_esc_returns_the_focus,
            ),
            (
                "a_dialog_request_is_hosted_and_esc_returns_the_focus",
                cases::a_dialog_request_is_hosted_and_esc_returns_the_focus,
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
        println!("\nhost: {} passed; {failed} failed", cases.len() - failed);
        if failed > 0 {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "macos"))]
    println!("host: skipped, GPUI windows run on macOS only");
}
