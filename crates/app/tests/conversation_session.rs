//! The conversation view in an off-screen window: typing sends a prompt, a
//! permission request answers with keys. A runner of its own (see `dialogs.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::sync::Arc;
    use std::sync::mpsc::{self, Receiver};

    use aval_desktop::features::conversation::driver::{Command, Event};
    use aval_desktop::features::conversation::session::Session;
    use aval_desktop_core::conversation::{Item, Permission, StopReason, Update};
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
        assert!(matches!(o.commands.try_recv(), Ok(Command::Prompt(t, _)) if t == "hola"));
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

    /// A command card links to the terminal only if the workspace holds it, and
    /// asks the window to show it.
    pub fn a_command_card_opens_only_a_terminal_the_workspace_holds() {
        use aval_desktop::features::conversation::session::SessionEvent;
        use aval_desktop_protocol::acp::terminals::Observed;
        let mut o = open();
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = asked.clone();
        let _sub = o.cx.update(|cx| {
            cx.subscribe(&o.view, move |_, ev: &SessionEvent, _| {
                if let SessionEvent::OpenTerminal(id) = ev {
                    sink.borrow_mut().push(id.clone());
                }
            })
        });
        let started = Observed::Started {
            id: "core-1".into(),
            command: "ls".into(),
            cwd: "/work".into(),
        };
        o.events.unbounded_send(Event::Terminal(started)).unwrap();
        o.cx.run_until_parked();
        let (view, mut cx) = (o.view.clone(), o.cx);
        view.update(&mut cx, |s, cx| s.open_terminal("core-1", cx));
        assert!(
            asked.borrow().is_empty(),
            "the workspace has no such terminal"
        );
        view.update(&mut cx, |s, cx| {
            s.set_openable(["core-1".to_string()].into(), cx);
            assert!(s.can_open("core-1") && !s.can_open("core-2"));
            s.open_terminal("core-1", cx);
        });
        assert_eq!(*asked.borrow(), ["core-1"]);
    }

    fn text(o: &Open) -> String {
        o.view
            .read_with(&o.cx, |s, _| s.composer().text().to_string())
    }

    /// Shift+Enter inserts a newline and sends nothing.
    pub fn shift_enter_inserts_a_newline() {
        let mut o = open();
        o.cx.simulate_keystrokes(o.window.into(), "a shift-enter b");
        o.cx.run_until_parked();
        assert_eq!(text(&o), "a\nb");
        assert!(o.commands.try_recv().is_err());
    }

    /// While a turn runs a message queues; Esc twice cancels; the cancelled
    /// turn's end sends the queued message.
    pub fn a_queued_message_goes_after_the_cancelled_turn() {
        let mut o = open();
        o.cx.simulate_keystrokes(o.window.into(), "a enter b enter");
        o.cx.run_until_parked();
        assert!(matches!(o.commands.try_recv(), Ok(Command::Prompt(t, _)) if t == "a"));
        assert!(
            o.commands.try_recv().is_err(),
            "the second goes to the queue"
        );
        assert_eq!(
            o.view.read_with(&o.cx, |s, _| s.composer().queue().len()),
            1
        );
        o.cx.simulate_keystrokes(o.window.into(), "escape escape");
        o.cx.run_until_parked();
        assert!(matches!(o.commands.try_recv(), Ok(Command::Cancel)));
        o.events
            .unbounded_send(Event::Finished(StopReason::Cancelled))
            .unwrap();
        o.cx.run_until_parked();
        assert!(matches!(o.commands.try_recv(), Ok(Command::Prompt(t, _)) if t == "b"));
    }

    /// A prompt that cannot be sent keeps the text and leaves the box idle.
    pub fn an_unsendable_prompt_returns_to_the_box() {
        let mut o = open();
        drop(o.commands);
        o.cx.simulate_keystrokes(o.window.into(), "a enter");
        o.cx.run_until_parked();
        let (text, running) = o.view.read_with(&o.cx, |s, _| {
            (s.composer().text().to_string(), s.composer().running())
        });
        assert_eq!(text, "a");
        assert!(!running);
    }

    /// A turn that fails sends the next queued message, like one that ends.
    pub fn a_failed_turn_sends_the_next_queued_message() {
        let mut o = open();
        o.cx.simulate_keystrokes(o.window.into(), "a enter b enter");
        o.cx.run_until_parked();
        assert!(matches!(o.commands.try_recv(), Ok(Command::Prompt(t, _)) if t == "a"));
        o.events
            .unbounded_send(Event::Failed("boom".into()))
            .unwrap();
        o.cx.run_until_parked();
        assert!(matches!(o.commands.try_recv(), Ok(Command::Prompt(t, _)) if t == "b"));
    }

    /// An open permission request ignores typing.
    pub fn a_permission_request_dims_and_ignores_input() {
        let mut o = open();
        o.events.unbounded_send(ask()).unwrap();
        o.cx.run_until_parked();
        o.cx.simulate_keystrokes(o.window.into(), "a b");
        o.cx.run_until_parked();
        assert_eq!(text(&o), "");
    }

    /// `/` at the start lists the agent's commands, filtered; Enter inserts the choice.
    pub fn slash_filters_the_agents_commands_and_enter_inserts() {
        let mut o = open();
        let names = vec!["plan".to_string(), "review".to_string()];
        o.events
            .unbounded_send(Event::Update(Update::Commands(names)))
            .unwrap();
        o.cx.run_until_parked();
        o.cx.simulate_keystrokes(o.window.into(), "/ r");
        o.cx.run_until_parked();
        let menu = o.view.read_with(&o.cx, |s, _| s.composer().menu().len());
        assert_eq!(menu, 1);
        o.cx.simulate_keystrokes(o.window.into(), "enter");
        o.cx.run_until_parked();
        assert_eq!(text(&o), "/review ");
        assert!(o.commands.try_recv().is_err());
    }

    /// `@` lists matching files; Enter writes the path, and sending carries the file as a link.
    pub fn at_adds_a_file_and_the_prompt_carries_it() {
        let mut o = open();
        let files = vec!["README.md".to_string(), "src/main.rs".to_string()];
        o.view.update(&mut o.cx, |s, cx| s.set_files(files, cx));
        o.cx.simulate_keystrokes(o.window.into(), "m space @ m a i n");
        o.cx.run_until_parked();
        let menu = o
            .view
            .read_with(&o.cx, |s, _| s.composer().mention_menu().len());
        assert_eq!(menu, 1);
        o.cx.simulate_keystrokes(o.window.into(), "enter");
        o.cx.run_until_parked();
        assert_eq!(text(&o), "m @src/main.rs ");
        assert!(o.commands.try_recv().is_err());
        o.cx.simulate_keystrokes(o.window.into(), "enter");
        o.cx.run_until_parked();
        let Ok(Command::Prompt(t, files)) = o.commands.try_recv() else {
            panic!("no prompt sent");
        };
        assert_eq!(t, "m @src/main.rs");
        assert_eq!(files, [std::path::PathBuf::from("~/code/aval/src/main.rs")]);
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
                "a_command_card_opens_only_a_terminal_the_workspace_holds",
                cases::a_command_card_opens_only_a_terminal_the_workspace_holds,
            ),
            (
                "escape_cancels_a_pending_request",
                cases::escape_cancels_a_pending_request,
            ),
            (
                "shift_enter_inserts_a_newline",
                cases::shift_enter_inserts_a_newline,
            ),
            (
                "a_queued_message_goes_after_the_cancelled_turn",
                cases::a_queued_message_goes_after_the_cancelled_turn,
            ),
            (
                "an_unsendable_prompt_returns_to_the_box",
                cases::an_unsendable_prompt_returns_to_the_box,
            ),
            (
                "a_failed_turn_sends_the_next_queued_message",
                cases::a_failed_turn_sends_the_next_queued_message,
            ),
            (
                "a_permission_request_dims_and_ignores_input",
                cases::a_permission_request_dims_and_ignores_input,
            ),
            (
                "slash_filters_the_agents_commands_and_enter_inserts",
                cases::slash_filters_the_agents_commands_and_enter_inserts,
            ),
            (
                "at_adds_a_file_and_the_prompt_carries_it",
                cases::at_adds_a_file_and_the_prompt_carries_it,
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
