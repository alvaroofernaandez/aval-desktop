//! The conversation view in an off-screen window: typing sends a prompt, a
//! permission request answers with keys. A runner of its own (see `dialogs.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::sync::Arc;
    use std::sync::mpsc::{self, Receiver};

    use aval_desktop::features::conversation::driver::{Command, Event};
    use aval_desktop::features::conversation::session::Session;
    use aval_desktop_core::conversation::{Item, Permission};
    use aval_desktop_core::settings::Theme;
    use futures::channel::mpsc::{UnboundedSender, unbounded};
    use gpui::{AppContext, AssetSource, Entity, VisualTestAppContext, WindowHandle, px, size};
    use serde_json::json;

    struct NoAssets;
    impl AssetSource for NoAssets {
        fn load(&self, _: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
            Ok(None)
        }
        fn list(&self, _: &str) -> gpui::Result<Vec<gpui::SharedString>> {
            Ok(Vec::new())
        }
    }

    struct Open {
        cx: VisualTestAppContext,
        window: WindowHandle<Session>,
        view: Entity<Session>,
        commands: Receiver<Command>,
        events: UnboundedSender<Event>,
    }

    fn open() -> Open {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(NoAssets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        let (tx, commands) = mpsc::channel();
        let (events, rx) = unbounded();
        let mut entity = None;
        let window = cx
            .open_offscreen_window(size(px(900.), px(700.)), |_, cx| {
                let view = cx.new(|cx| {
                    let mut s = Session::new(Theme::Dark, "Claude Code", "~/code/aval", cx);
                    s.connect(tx, rx, cx);
                    s
                });
                entity = Some(view.clone());
                view
            })
            .unwrap();
        let view = entity.unwrap();
        window
            .update(&mut cx, |s, window, cx| {
                window.focus(&gpui::Focusable::focus_handle(s, cx), cx)
            })
            .unwrap();
        cx.run_until_parked();
        Open {
            cx,
            window,
            view,
            commands,
            events,
        }
    }

    fn ask() -> Event {
        let params = json!({"toolCall": {"toolCallId": "t1", "title": "Ejecutar los tests"},
            "options": [{"optionId": "opt-once", "name": "Allow", "kind": "allow_once"}]});
        Event::Ask(Permission::from_request(&json!(100), &params).unwrap())
    }

    /// Typing and Enter send the prompt and put the user's message in the transcript.
    pub fn typing_and_enter_send_a_prompt() {
        let mut o = open();
        o.cx.simulate_keystrokes(o.window.into(), "h o l a enter");
        o.cx.run_until_parked();
        assert!(matches!(o.commands.try_recv(), Ok(Command::Prompt(t)) if t == "hola"));
        let items = o.view.read_with(&o.cx, |s, _| s.transcript().items().len());
        assert_eq!(items, 1);
    }

    /// Key 1 answers the card with the offered option; Esc then has nothing to cancel.
    pub fn a_permission_request_answers_with_its_key() {
        let mut o = open();
        o.events.unbounded_send(ask()).unwrap();
        o.cx.run_until_parked();
        assert!(
            o.view
                .read_with(&o.cx, |s, _| s.transcript().pending.is_some())
        );
        o.cx.simulate_keystrokes(o.window.into(), "1");
        o.cx.run_until_parked();
        let Ok(Command::Respond { id, result }) = o.commands.try_recv() else {
            panic!("no answer sent");
        };
        assert_eq!(id, json!(100));
        assert_eq!(result["outcome"]["optionId"], "opt-once");
        let last = o
            .view
            .read_with(&o.cx, |s, _| s.transcript().items().last().cloned());
        assert!(matches!(last, Some(Item::Receipt(_))));
    }

    /// Esc on a pending request answers `cancelled`.
    pub fn escape_cancels_a_pending_request() {
        let mut o = open();
        o.events.unbounded_send(ask()).unwrap();
        o.cx.run_until_parked();
        o.cx.simulate_keystrokes(o.window.into(), "escape");
        o.cx.run_until_parked();
        let Ok(Command::Respond { result, .. }) = o.commands.try_recv() else {
            panic!("no answer sent");
        };
        assert_eq!(result["outcome"]["outcome"], "cancelled");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    {
        let cases: &[(&str, fn())] = &[
            (
                "typing_and_enter_send_a_prompt",
                cases::typing_and_enter_send_a_prompt,
            ),
            (
                "a_permission_request_answers_with_its_key",
                cases::a_permission_request_answers_with_its_key,
            ),
            (
                "escape_cancels_a_pending_request",
                cases::escape_cancels_a_pending_request,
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
            "\nconversation_session: {} passed; {failed} failed",
            cases.len() - failed
        );
        if failed > 0 {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "macos"))]
    println!("conversation_session: skipped, GPUI windows run on macOS only");
}
