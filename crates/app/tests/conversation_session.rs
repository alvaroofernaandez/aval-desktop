//! The conversation view in an off-screen window: typing sends a prompt, a
//! permission request answers with keys. A runner of its own (see `dialogs.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::sync::Arc;
    use std::sync::mpsc::{self, Receiver};

    use aval_desktop::features::conversation::driver::{Command, Event};
    use aval_desktop::features::conversation::session::{Card, Session, SessionEvent};
    use aval_desktop_core::conversation::chips::Level;
    use aval_desktop_core::conversation::{
        Item, Permission, PlanEntry, SlashCommand, StopReason, Update,
    };
    use aval_desktop_core::hub_relay::State;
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

    /// A taller window is clipped by the display of the macOS CI runner.
    const HEIGHT: f32 = 640.;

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
            .open_offscreen_window(size(px(900.), px(HEIGHT)), |_, cx| {
                let view = cx.new(|cx| {
                    let mut s = Session::new(Theme::Dark, "claude", "~/code/aval", cx);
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

    /// The middle of the chips, over the composer.
    const CHIP: f32 = HEIGHT - 16. - 112. - 8. - 14.;

    fn click(o: &mut Open, x: f32, y: f32) {
        o.cx.simulate_click(
            o.window.into(),
            gpui::point(px(x), px(y)),
            Default::default(),
        );
        o.cx.run_until_parked();
    }

    /// Helpers `h1` to `hn`, each at work on a step of its own.
    fn start_helpers(o: &mut Open, n: usize) {
        use aval_desktop_core::conversation::wire;
        for i in 1..=n {
            let helper = format!("h{i}");
            for (id, parent) in [(&helper, None), (&format!("s{i}"), Some(&helper))] {
                let call = json!({"update": {"sessionUpdate": "tool_call", "toolCallId": id,
                    "title": id, "status": "in_progress", "rawInput": {"prompt": "Look"},
                    "_meta": {"claudeCode": {"parentToolUseId": parent}}}});
                let event = Event::Update(wire::update(&call).unwrap());
                o.events.unbounded_send(event).unwrap();
            }
        }
        o.cx.run_until_parked();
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

    /// What is typed while the past loads waits for it, so it lands after the replay.
    pub fn a_message_typed_while_resuming_goes_after_the_replay() {
        let mut o = open();
        o.view
            .update(&mut o.cx, |s, _| s.resuming("s7", "arregla el login"));
        o.cx.simulate_keystrokes(o.window.into(), "h o l a enter");
        o.cx.run_until_parked();
        assert!(o.commands.try_recv().is_err(), "sent before the replay");
        for event in [Event::Update(Update::User("antes".into())), Event::Resumed] {
            o.events.unbounded_send(event).unwrap();
        }
        o.cx.run_until_parked();
        assert!(matches!(o.commands.try_recv(), Ok(Command::Prompt(t, _)) if t == "hola"));
        let items = o
            .view
            .read_with(&o.cx, |s, _| s.transcript().items().to_vec());
        assert_eq!(
            items,
            [Item::User("antes".into()), Item::User("hola".into())]
        );
    }

    /// Nothing runs yet: Esc leaves instead of arming a cancel.
    pub fn esc_while_resuming_closes() {
        let mut o = open();
        o.view
            .update(&mut o.cx, |s, _| s.resuming("s7", "arregla el login"));
        let closed = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = closed.clone();
        let _sub = o.cx.update(|cx| {
            cx.subscribe(&o.view, move |_, ev: &SessionEvent, _| {
                seen.set(matches!(ev, SessionEvent::Close))
            })
        });
        o.cx.simulate_keystrokes(o.window.into(), "escape");
        o.cx.run_until_parked();
        assert!(closed.get());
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

    /// What the session asks of the window, as `switch:<id>` or `settings`.
    fn asked(o: &mut Open) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
        use aval_desktop::features::conversation::session::SessionEvent;
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = asked.clone();
        let sub = o.cx.update(|cx| {
            cx.subscribe(&o.view, move |_, ev: &SessionEvent, _| match ev {
                SessionEvent::SwitchAgent(id) => sink.borrow_mut().push(format!("switch:{id}")),
                SessionEvent::OpenSettings => sink.borrow_mut().push("settings".into()),
                _ => {}
            })
        });
        std::mem::forget(sub);
        asked
    }

    /// Ctrl+K opens "Agente y modelo"; the arrows and Enter pick another agent.
    pub fn the_agent_picker_selects_with_the_keyboard() {
        let mut o = open();
        let asked = asked(&mut o);
        o.cx.simulate_keystrokes(o.window.into(), "ctrl-k");
        o.cx.run_until_parked();
        assert!(
            o.view
                .read_with(&o.cx, |s, _| s.composer().picker().is_some())
        );
        o.cx.simulate_keystrokes(o.window.into(), "down enter");
        o.cx.run_until_parked();
        assert_eq!(*asked.borrow(), ["switch:codex"]);
        o.cx.simulate_keystrokes(o.window.into(), "ctrl-k up enter");
        o.cx.run_until_parked();
        assert_eq!(*asked.borrow(), ["switch:codex", "settings"]);
    }

    /// Shift+Tab lists the modes of `session/new`; choosing one sends `session/set_mode`.
    pub fn a_mode_row_sends_set_mode() {
        use aval_desktop_core::conversation::Mode;
        let mut o = open();
        let mode = |id: &str| Mode {
            id: id.into(),
            name: id.into(),
        };
        let update = Update::Modes {
            available: vec![mode("default"), mode("plan")],
            current: Some("default".into()),
        };
        o.events.unbounded_send(Event::Update(update)).unwrap();
        o.cx.run_until_parked();
        o.cx.simulate_keystrokes(o.window.into(), "shift-tab down enter");
        o.cx.run_until_parked();
        assert!(matches!(o.commands.try_recv(), Ok(Command::SetMode(m)) if m == "plan"));
    }

    /// The context and cost chips stay hidden until a `usage_update` arrives.
    pub fn the_usage_chips_wait_for_usage_data() {
        let o = open();
        let chips = |o: &Open| o.view.read_with(&o.cx, |s, _| s.chips(false));
        let before = chips(&o);
        assert_eq!((before.context, before.cost), (None, None));
        let usage = Update::Usage {
            used: 38,
            size: 100,
            cost_cents: Some(42),
        };
        o.events.unbounded_send(Event::Update(usage)).unwrap();
        o.cx.run_until_parked();
        let after = chips(&o);
        let cost =
            aval_desktop_core::i18n::format_cost(aval_desktop_core::i18n::active_locale(), 0.42);
        assert_eq!(after.context, Some((38, Level::Normal)));
        assert_eq!(after.cost, Some(cost));
    }

    /// The ring warns from relay's thresholds, and only while relay is on.
    pub fn the_ring_warns_while_relay_is_on() {
        let mut o = open();
        let usage = Update::Usage {
            used: 52,
            size: 100,
            cost_cents: None,
        };
        o.events.unbounded_send(Event::Update(usage)).unwrap();
        o.cx.run_until_parked();
        for (state, level) in [(State::Active, Level::Warn), (State::Paused, Level::Normal)] {
            o.view.update(&mut o.cx, |s, cx| s.set_relay(state, cx));
            let context = o.view.read_with(&o.cx, |s, _| s.chips(false).context);
            assert_eq!(context, Some((52, level)));
        }
    }

    /// A click on the ring opens its card, another closes it, and Esc closes it without
    /// closing the conversation. Its button sends the agent's command past the draft.
    pub fn the_ring_opens_its_card_and_makes_room() {
        let mut o = open();
        let closed = std::rc::Rc::new(std::cell::Cell::new(false));
        let sink = closed.clone();
        let _sub = o.cx.update(|cx| {
            cx.subscribe(&o.view, move |_, ev: &SessionEvent, _| {
                sink.set(sink.get() || matches!(ev, SessionEvent::Close))
            })
        });
        let usage = Update::Usage {
            used: 52,
            size: 100,
            cost_cents: None,
        };
        let compact = Update::Commands(vec![SlashCommand {
            name: "compact".into(),
            description: String::new(),
        }]);
        for update in [usage, compact] {
            o.events.unbounded_send(Event::Update(update)).unwrap();
        }
        o.cx.run_until_parked();
        let card = |o: &Open| o.view.read_with(&o.cx, |s, _| s.card());
        let click = |o: &mut Open, x: f32, y: f32| {
            let at = gpui::point(px(x), px(y));
            o.cx.simulate_click(o.window.into(), at, Default::default());
            o.cx.run_until_parked();
        };
        // The ring ends 10 px left of Enviar, in the last 32 px of the box.
        let ring = (715., HEIGHT - 16. - 11. - 16.);
        for shown in [Some(Card::Context), None, Some(Card::Context)] {
            click(&mut o, ring.0, ring.1);
            assert_eq!(card(&o), shown);
        }
        o.cx.simulate_keystrokes(o.window.into(), "escape");
        assert_eq!(card(&o), None);
        assert!(!closed.get(), "Esc closed the conversation");

        o.cx.simulate_keystrokes(o.window.into(), "h i");
        click(&mut o, ring.0, ring.1);
        // Without relay the button and its two lines end the card, 8 px over the box.
        click(
            &mut o,
            370.,
            HEIGHT - 16. - 112. - 8. - 15. - 32. - 6. - 14.,
        );
        assert_eq!(card(&o), None);
        let sent = match o.commands.try_recv() {
            Ok(Command::Prompt(text, _)) => Some(text),
            _ => None,
        };
        assert_eq!(sent.as_deref(), Some("/compact"));
        let draft = (o.view).read_with(&o.cx, |s, _| s.composer().text().to_string());
        assert_eq!(draft, "hi");
    }

    /// The chip is over the box, and a click on it asks the window for the plan.
    pub fn the_tasks_chip_asks_for_the_plan() {
        let mut o = open();
        let asked = std::rc::Rc::new(std::cell::Cell::new(0));
        let seen = asked.clone();
        let _sub = o.cx.update(|cx| {
            cx.subscribe(&o.view, move |_, ev: &SessionEvent, _| {
                seen.set(seen.get() + usize::from(matches!(ev, SessionEvent::OpenPlan)))
            })
        });
        // The column is 680 px wide in 900; the box is 112 px high, 16 px over the edge.
        let chip = gpui::point(px(110. + 30.), px(HEIGHT - 16. - 112. - 8. - 14.));
        o.cx.simulate_click(o.window.into(), chip, Default::default());
        assert_eq!(asked.get(), 0, "a chip with nothing to show");
        let entry = PlanEntry {
            text: "x".into(),
            high: false,
            done: false,
        };
        let plan = Event::Update(Update::Plan(vec![entry]));
        o.events.unbounded_send(plan).unwrap();
        o.cx.run_until_parked();
        o.cx.simulate_click(o.window.into(), chip, Default::default());
        o.cx.run_until_parked();
        assert_eq!(asked.get(), 1);
    }

    /// A second click or Esc closes the card, and Esc leaves the conversation open;
    /// a row shows the terminal of its process.
    pub fn the_processes_card_opens_closes_and_shows_a_terminal() {
        use aval_desktop_core::conversation::chips::Kind;
        use aval_desktop_protocol::acp::terminals::Observed;
        let mut o = open();
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = asked.clone();
        let _sub = o.cx.update(|cx| {
            cx.subscribe(&o.view, move |_, ev: &SessionEvent, _| match ev {
                SessionEvent::OpenTerminal(id) => sink.borrow_mut().push(id.clone()),
                SessionEvent::Close => sink.borrow_mut().push("closed".into()),
                _ => {}
            })
        });
        let started = Observed::Started {
            id: "core-1".into(),
            command: "pnpm dev".into(),
            cwd: "/work".into(),
        };
        for event in [
            Event::Terminal(started),
            Event::Finished(StopReason::EndTurn),
        ] {
            o.events.unbounded_send(event).unwrap();
        }
        o.view.update(&mut o.cx, |s, cx| {
            s.set_openable(["core-1".to_string()].into(), cx)
        });
        o.cx.run_until_parked();
        let card = |o: &Open| o.view.read_with(&o.cx, |s, _| s.card());
        let click = |o: &mut Open, x: f32, y: f32| {
            o.cx.simulate_click(
                o.window.into(),
                gpui::point(px(x), px(y)),
                Default::default(),
            );
            o.cx.run_until_parked();
        };
        // The chip is 28 px high, 8 px over the box; the card ends 8 px over the chip.
        let chip = HEIGHT - 16. - 112. - 8. - 14.;
        click(&mut o, 140., chip);
        assert_eq!(card(&o), Some(Card::Chip(Kind::Processes)));
        click(&mut o, 140., chip);
        assert_eq!(card(&o), None, "the second click closes it");
        click(&mut o, 140., chip);
        o.cx.simulate_keystrokes(o.window.into(), "escape");
        o.cx.run_until_parked();
        assert_eq!(card(&o), None, "Esc closes it");
        assert!(asked.borrow().is_empty(), "and only the card");
        click(&mut o, 140., chip);
        click(&mut o, 200., chip - 14. - 8. - 6. - 20.);
        assert_eq!(*asked.borrow(), ["core-1"]);
        assert_eq!(card(&o), None, "the terminal takes its place");
        click(&mut o, 140., chip);
        let names = vec![SlashCommand {
            name: "test".into(),
            description: String::new(),
        }];
        let names = Event::Update(Update::Commands(names));
        o.events.unbounded_send(names).unwrap();
        o.cx.simulate_keystrokes(o.window.into(), "/");
        o.cx.run_until_parked();
        assert_eq!(card(&o), None, "a menu of the box takes its place");
        o.cx.simulate_keystrokes(o.window.into(), "backspace");
        o.events.unbounded_send(ask()).unwrap();
        o.cx.run_until_parked();
        assert_eq!(card(&o), Some(Card::Chip(Kind::Processes)));
        o.cx.simulate_keystrokes(o.window.into(), "escape");
        o.cx.run_until_parked();
        assert_eq!(card(&o), None);
        let pending = |s: &Session| s.transcript().pending.is_some();
        assert!(
            o.view.read_with(&o.cx, |s, _| pending(s)),
            "that Esc is not an answer"
        );
    }

    /// The Ayudantes chip opens the list of helpers.
    pub fn the_helpers_chip_opens_its_card() {
        use aval_desktop_core::conversation::chips::Kind;
        use aval_desktop_core::conversation::{StepKind, StepState, ToolCall};
        let mut o = open();
        for (id, parent) in [("h", None), ("s", Some("h"))] {
            let call = ToolCall {
                id: id.into(),
                title: id.into(),
                kind: StepKind::Other,
                state: StepState::Working,
                diff: None,
                parent: parent.map(str::to_string),
                prompt: None,
                result: None,
            };
            let event = Event::Update(Update::Call(call));
            o.events.unbounded_send(event).unwrap();
        }
        o.cx.run_until_parked();
        for card in [Some(Card::Chip(Kind::Helpers)), None] {
            o.cx.simulate_click(
                o.window.into(),
                gpui::point(px(140.), px(HEIGHT - 16. - 112. - 8. - 14.)),
                Default::default(),
            );
            o.cx.run_until_parked();
            assert_eq!(o.view.read_with(&o.cx, |s, _| s.card()), card);
        }
    }

    /// A row of the helpers card opens that helper's activity beside the conversation.
    pub fn a_helper_row_opens_its_activity() {
        use aval_desktop_core::conversation::chips::Kind;
        let mut o = open();
        let closed = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = closed.clone();
        let _sub = o.cx.update(|cx| {
            cx.subscribe(&o.view, move |_, ev: &SessionEvent, _| {
                if matches!(ev, SessionEvent::Close) {
                    seen.set(true)
                }
            })
        });
        start_helpers(&mut o, 2);
        let shown = |o: &Open| {
            o.view
                .read_with(&o.cx, |s, _| (s.activity().map(str::to_string), s.card()))
        };
        // The chip, then the last row: 48 px high, over the card's edge and the 8 px gap.
        let last = CHIP - 14. - 8. - 7. - 24.;
        click(&mut o, 140., CHIP);
        click(&mut o, 200., last);
        assert_eq!(shown(&o), (Some("h2".into()), None));
        o.cx.simulate_keystrokes(o.window.into(), "escape");
        o.cx.run_until_parked();
        assert_eq!(shown(&o), (None, None), "Esc closes the panel");
        assert!(!closed.get(), "and only the panel");
        click(&mut o, 140., CHIP);
        click(&mut o, 200., last - 48.);
        assert_eq!(shown(&o).0.as_deref(), Some("h1"));
        // "Volver a los ayudantes": 28 px wide, 8 px into the 260 px panel.
        click(&mut o, 900. - 260. + 8. + 14., 18.);
        assert_eq!(shown(&o), (None, Some(Card::Chip(Kind::Helpers))));
    }

    /// ↑ ↓ choose in the helpers card and Enter opens, until something is typed.
    pub fn the_arrows_and_enter_open_a_helper() {
        let mut o = open();
        start_helpers(&mut o, 2);
        let keys = |o: &mut Open, keys: &str| {
            o.cx.simulate_keystrokes(o.window.into(), keys);
            o.cx.run_until_parked();
            o.view
                .read_with(&o.cx, |s, _| s.activity().map(str::to_string))
        };
        click(&mut o, 140., CHIP);
        assert_eq!(keys(&mut o, "down enter").as_deref(), Some("h2"));
        keys(&mut o, "escape");
        click(&mut o, 140., CHIP);
        assert_eq!(keys(&mut o, "enter").as_deref(), Some("h1"), "the first");
        keys(&mut o, "escape");
        click(&mut o, 140., CHIP);
        assert_eq!(keys(&mut o, "up enter").as_deref(), Some("h2"), "it wraps");
        keys(&mut o, "escape");
        click(&mut o, 140., CHIP);
        assert_eq!(keys(&mut o, "down h o l a enter"), None, "Enter sends");
        assert!(matches!(o.commands.try_recv(), Ok(Command::Prompt(t, _)) if t == "hola"));
    }

    /// The card shows six helpers or so: the arrows bring the chosen one into view.
    pub fn the_helpers_card_scrolls_to_the_chosen_row() {
        let mut o = open();
        start_helpers(&mut o, 9);
        let scrolled = |o: &Open| o.view.read_with(&o.cx, |s, _| s.helpers_scrolled());
        click(&mut o, 140., CHIP);
        assert_eq!(scrolled(&o), 0.);
        o.cx.simulate_keystrokes(o.window.into(), "up");
        o.cx.run_until_parked();
        assert!(scrolled(&o) > 100., "at {}", scrolled(&o));
        // Opened again, it starts at the first.
        click(&mut o, 140., CHIP);
        click(&mut o, 140., CHIP);
        assert_eq!(scrolled(&o), 0.);
    }

    /// The Cambios chip opens its card: a file, or all of them, asks for the review.
    pub fn the_changes_card_opens_the_review() {
        use aval_desktop_core::conversation::chips::Kind;
        use aval_desktop_core::conversation::{Diff, StepKind, StepState, ToolCall};
        let mut o = open();
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = asked.clone();
        let _sub = o.cx.update(|cx| {
            cx.subscribe(&o.view, move |_, ev: &SessionEvent, _| {
                if let SessionEvent::OpenReview(file) = ev {
                    sink.borrow_mut().push(file.clone())
                }
            })
        });
        let edit = ToolCall {
            id: "1".into(),
            title: "Edit".into(),
            kind: StepKind::Edit,
            state: StepState::Done,
            diff: Some(Diff {
                path: "src/a.rs".into(),
                old: "a".into(),
                new: "b".into(),
            }),
            parent: None,
            prompt: None,
            result: None,
        };
        for event in [
            Event::Update(Update::Call(edit)),
            Event::Finished(StopReason::EndTurn),
        ] {
            o.events.unbounded_send(event).unwrap();
        }
        o.cx.run_until_parked();
        let card = |o: &Open| o.view.read_with(&o.cx, |s, _| s.card());
        let click = |o: &mut Open, x: f32, y: f32| {
            o.cx.simulate_click(
                o.window.into(),
                gpui::point(px(x), px(y)),
                Default::default(),
            );
            o.cx.run_until_parked();
        };
        let chip = HEIGHT - 16. - 112. - 8. - 14.;
        // The card ends 22 px over the middle of the chip: 47 px of footer, then the row.
        for y in [chip - 22. - 54. - 16., chip - 22. - 24.] {
            click(&mut o, 140., chip);
            assert_eq!(card(&o), Some(Card::Chip(Kind::Changes)));
            click(&mut o, 480., y);
            assert_eq!(card(&o), None, "the review takes its place");
        }
        let file = std::path::PathBuf::from("~/code/aval/src/a.rs");
        assert_eq!(*asked.borrow(), [Some(file), None]);
    }

    /// With the core link down the message waits in the box; coming back does not send it.
    pub fn offline_keeps_the_draft_and_reconnecting_does_not_send_it() {
        let mut o = open();
        o.view.update(&mut o.cx, |s, cx| s.set_offline(true, cx));
        o.cx.simulate_keystrokes(o.window.into(), "h o l a enter");
        o.cx.run_until_parked();
        assert_eq!(text(&o), "hola");
        assert!(o.commands.try_recv().is_err());
        o.view.update(&mut o.cx, |s, cx| s.set_offline(false, cx));
        o.cx.run_until_parked();
        assert_eq!(text(&o), "hola");
        assert!(o.commands.try_recv().is_err());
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
        let names = ["plan", "review"].map(|name| SlashCommand {
            name: name.into(),
            description: String::new(),
        });
        o.events
            .unbounded_send(Event::Update(Update::Commands(names.into())))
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

    /// The menus show five or so rows: the arrows bring the selected one into view.
    pub fn the_menu_scrolls_to_the_selected_row() {
        let mut o = open();
        let scrolled = |o: &Open| o.view.read_with(&o.cx, |s, _| s.menu_scrolled());
        let commands = (0..9).map(|i| SlashCommand {
            name: format!("c{i}"),
            description: String::new(),
        });
        o.events
            .unbounded_send(Event::Update(Update::Commands(commands.collect())))
            .unwrap();
        o.cx.run_until_parked();
        o.cx.simulate_keystrokes(o.window.into(), "/");
        o.cx.run_until_parked();
        assert_eq!(scrolled(&o), 0.);
        for _ in 0..8 {
            o.cx.simulate_keystrokes(o.window.into(), "down");
            o.cx.run_until_parked();
        }
        assert!(scrolled(&o) > 100., "at {}", scrolled(&o));
        // Typing filters and selects the first again.
        o.cx.simulate_keystrokes(o.window.into(), "c");
        o.cx.run_until_parked();
        assert_eq!(scrolled(&o), 0.);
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
                "a_message_typed_while_resuming_goes_after_the_replay",
                cases::a_message_typed_while_resuming_goes_after_the_replay,
            ),
            (
                "esc_while_resuming_closes",
                cases::esc_while_resuming_closes,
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
                "the_menu_scrolls_to_the_selected_row",
                cases::the_menu_scrolls_to_the_selected_row,
            ),
            (
                "the_helpers_chip_opens_its_card",
                cases::the_helpers_chip_opens_its_card,
            ),
            (
                "a_helper_row_opens_its_activity",
                cases::a_helper_row_opens_its_activity,
            ),
            (
                "the_arrows_and_enter_open_a_helper",
                cases::the_arrows_and_enter_open_a_helper,
            ),
            (
                "the_helpers_card_scrolls_to_the_chosen_row",
                cases::the_helpers_card_scrolls_to_the_chosen_row,
            ),
            (
                "the_changes_card_opens_the_review",
                cases::the_changes_card_opens_the_review,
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
            (
                "the_agent_picker_selects_with_the_keyboard",
                cases::the_agent_picker_selects_with_the_keyboard,
            ),
            (
                "offline_keeps_the_draft_and_reconnecting_does_not_send_it",
                cases::offline_keeps_the_draft_and_reconnecting_does_not_send_it,
            ),
            (
                "a_mode_row_sends_set_mode",
                cases::a_mode_row_sends_set_mode,
            ),
            (
                "the_ring_warns_while_relay_is_on",
                cases::the_ring_warns_while_relay_is_on,
            ),
            (
                "the_ring_opens_its_card_and_makes_room",
                cases::the_ring_opens_its_card_and_makes_room,
            ),
            (
                "the_usage_chips_wait_for_usage_data",
                cases::the_usage_chips_wait_for_usage_data,
            ),
            (
                "the_tasks_chip_asks_for_the_plan",
                cases::the_tasks_chip_asks_for_the_plan,
            ),
            (
                "the_processes_card_opens_closes_and_shows_a_terminal",
                cases::the_processes_card_opens_closes_and_shows_a_terminal,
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
