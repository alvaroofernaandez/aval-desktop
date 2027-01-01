//! The window hosts a dialog over its scrim and gives the focus back to the
//! element that opened it. A runner of its own, because GPUI's Mac platform
//! needs the main thread (see `visual.rs`).

#[cfg(target_os = "macos")]
mod support {
    pub mod http;
}

#[cfg(target_os = "macos")]
mod cases {
    use std::sync::Arc;

    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;
    use std::sync::Mutex;
    use std::time::Duration;

    use aval_desktop::features::app_life::calls::Running;
    use aval_desktop::features::app_life::guard::{Done, Found, Guard, blocking};
    use aval_desktop::features::review::session::State as ReviewState;
    use aval_desktop::features::settings::sections::UpdateAction;
    use aval_desktop::features::workspace::commands::{self, Cmd, Reply};
    use aval_desktop::features::workspace::frame::{FrameModel, FrameView};
    use aval_desktop::features::workspace::link::Workspace;
    use aval_desktop_core::agents::{Entry, Prompt, Roster, State as Live};
    use aval_desktop_core::app_life::PROBE_SECS;
    use aval_desktop_core::app_life::{Agent, AgentState, Reopen};
    use aval_desktop_core::decisions::{Decision, Kind};
    use aval_desktop_core::inbox::Kind as NoticeKind;
    use aval_desktop_core::settings::Theme;
    use aval_desktop_core::update::Event as UpdateEvent;
    use aval_desktop_core::workspace::{Dir, Listed, Node, Space, State, Tab, Terminal, Tree};
    use aval_desktop_protocol::fake::{FakeCore, Script};
    use gpui::{AppContext, AssetSource, Entity, VisualTestAppContext, WindowHandle, px, size};

    pub mod asks;
    pub mod checklist;
    pub mod close;
    pub mod conversation;
    pub mod diagram;
    pub mod git;
    pub mod history;
    pub mod hub;
    pub mod hub_backups;
    pub mod hub_decks;
    pub mod hub_memory;
    pub mod hub_notes;
    pub mod hub_relay;
    pub mod hub_skills;
    pub mod kanban;
    pub mod overlays;
    pub mod plan;
    pub mod sounds;
    pub mod table;
    pub mod tabs;
    pub mod water;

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
        open_with(Guard::default())
    }

    fn open_with(
        guard: Guard,
    ) -> (
        VisualTestAppContext,
        WindowHandle<FrameView>,
        Entity<FrameView>,
    ) {
        open_sized_with(1280., 820., guard)
    }

    fn open_sized(
        width: f32,
        height: f32,
    ) -> (
        VisualTestAppContext,
        WindowHandle<FrameView>,
        Entity<FrameView>,
    ) {
        open_sized_with(width, height, Guard::default())
    }

    fn open_sized_with(
        width: f32,
        height: f32,
        guard: Guard,
    ) -> (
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
            .open_offscreen_window(size(px(width), px(height)), |_, cx| {
                let model = FrameModel::new(&Workspace::default(), None, None);
                let view = cx.new(|_| {
                    FrameView::new(model, Theme::Dark)
                        .with_guard(guard)
                        .with_version("0.5.2")
                });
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

    /// One space with a `main` tab of three panes: `main.p0`, `main.p1`, `main.p2`.
    fn tree() -> Tree {
        let terminal = |n: usize| Terminal {
            id: format!("main.t{n}"),
            cwd: "/".into(),
            command: vec!["zsh".into()],
            state: State::Alive,
            exit_code: 0,
            parent_id: None,
        };
        let tab = Tab {
            id: "main".into(),
            name: "main".into(),
            layout: Node::Pane {
                pane: "main.p0".into(),
            },
            panes: (0..3)
                .map(|n| (format!("main.p{n}"), terminal(n)))
                .collect(),
        };
        Tree {
            workspaces: vec![Space {
                id: "aval".into(),
                name: "aval".into(),
                tabs: vec![tab],
            }],
            stale: false,
            model: false,
        }
    }

    /// Decision of the `main` tab's `pane`, blocked since `since` seconds.
    fn decision(pane: &str, since: u64) -> Decision {
        Decision {
            pane: pane.into(),
            agent: "claude".into(),
            kind: None,
            msg: None,
            tool: None,
            why: None,
            risk: None,
            since,
        }
    }

    fn focused_pane(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> String {
        frame.read_with(cx, |v, _| {
            let boxes = v.model.columns.iter().flat_map(|c| &c.panes);
            boxes.filter(|p| p.focused).map(|p| p.id.clone()).collect()
        })
    }

    /// A `Ready` workspace over `tree()` with one agent per `(terminal, state)`.
    fn ready(agents: &[(&str, Live)]) -> Workspace {
        use aval_desktop_protocol::link::LinkState;
        let entries = agents.iter().map(|(t, s)| agent(t, *s, None)).collect();
        Workspace {
            link: LinkState::Ready,
            tree: tree(),
            agents: Roster::from_snapshot(entries),
        }
    }

    fn feed(cx: &mut VisualTestAppContext, window: WindowHandle<FrameView>, ws: Workspace) {
        window
            .update(cx, |view, _, cx| view.set_workspace(ws, cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn bell(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> u32 {
        frame.read_with(cx, |v, _| v.model.titlebar.bell)
    }

    fn unread(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> u32 {
        frame.read_with(cx, |v, _| v.inbox().unread())
    }

    /// Two blocked rosters for one terminal are one notice, counted by the
    /// bell and not by the decisions pill; leaving `blocked` clears it.
    pub fn a_blocked_agent_raises_one_notice_and_the_bell_counts_it() {
        let (mut cx, window, frame) = open();
        feed(&mut cx, window, ready(&[("main.t1", Live::Blocked)]));
        feed(&mut cx, window, ready(&[("main.t1", Live::Blocked)]));
        assert_eq!(frame.read_with(&cx, |v, _| v.inbox().len()), 1);
        assert_eq!(bell(&cx, &frame), 1);
        assert_eq!(frame.read_with(&cx, |v, _| v.model.titlebar.decisions), 1);
        feed(&mut cx, window, ready(&[("main.t1", Live::Working)]));
        assert_eq!(bell(&cx, &frame), 0);
        assert_eq!(frame.read_with(&cx, |v, _| v.model.titlebar.decisions), 0);
    }

    /// A finished agent leaves a notice that the next rosters do not repeat,
    /// and a terminal that exits takes its blocked notice with it.
    pub fn a_finished_agent_raises_a_notice_once_and_an_exit_clears_a_blocked_one() {
        let (mut cx, window, frame) = open();
        feed(
            &mut cx,
            window,
            ready(&[("main.t1", Live::Working), ("main.t2", Live::Blocked)]),
        );
        let done = || ready(&[("main.t1", Live::Done), ("main.t2", Live::Blocked)]);
        feed(&mut cx, window, done());
        assert_eq!(unread(&cx, &frame), 2);
        window
            .update(&mut cx, |view, _, cx| view.mark_all_read(cx))
            .unwrap();
        feed(&mut cx, window, done());
        assert_eq!(unread(&cx, &frame), 0, "the same state is not news");
        feed(&mut cx, window, ready(&[("main.t1", Live::Done)]));
        let blocked_gone = frame.read_with(&cx, |v, _| {
            v.inbox().is_open("main.t2", NoticeKind::Blocked)
        });
        assert!(!blocked_gone, "t2 exited");
    }

    /// The bell opens the menu; Enter on a row focuses that notice's pane,
    /// marks it read and closes the menu.
    pub fn the_bell_opens_the_menu_and_opening_a_notice_focuses_its_pane() {
        use aval_desktop::features::workspace::titlebar::TitleBarEvent;
        let (mut cx, window, frame) = open();
        feed(&mut cx, window, ready(&[("main.t2", Live::Blocked)]));
        window
            .update(&mut cx, |view, window, cx| {
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        assert_eq!(focused_pane(&cx, &frame), "main.p0");
        let bar = frame.read_with(&cx, |v, _| v.titlebar_entity().unwrap());
        cx.update(|cx| bar.update(cx, |_, cx| cx.emit(TitleBarEvent::Bell)));
        cx.run_until_parked();
        assert!(
            frame.read_with(&cx, |v, _| v.dialog_open()),
            "the bell opens it"
        );
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        assert!(
            !frame.read_with(&cx, |v, _| v.dialog_open()),
            "opening closes it"
        );
        assert_eq!(focused_pane(&cx, &frame), "main.p2");
        assert_eq!(unread(&cx, &frame), 0);
        assert_eq!(bell(&cx, &frame), 0);
    }

    /// `inbox.open` is an action of the palette and the leader.
    pub fn the_inbox_open_action_shows_the_menu() {
        let (mut cx, window, frame) = open();
        feed(&mut cx, window, ready(&[("main.t1", Live::Blocked)]));
        window
            .update(&mut cx, |view, window, cx| {
                view.act("inbox.open", window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()));
    }

    /// "Marcar todo como leído" leaves "0 sin leer" and no badge.
    pub fn mark_all_leaves_no_badge() {
        let (mut cx, window, frame) = open();
        feed(
            &mut cx,
            window,
            ready(&[("main.t1", Live::Blocked), ("main.t2", Live::Blocked)]),
        );
        assert_eq!(bell(&cx, &frame), 2);
        window
            .update(&mut cx, |view, _, cx| view.mark_all_read(cx))
            .unwrap();
        assert_eq!(bell(&cx, &frame), 0);
        let text = frame.read_with(&cx, |v, _| v.inbox().view(wall()).unread);
        assert_eq!(text, "0 sin leer");
    }

    fn wall() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    fn open_with_state(
        path: &std::path::Path,
    ) -> (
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
                let view =
                    cx.new(|_| FrameView::new(model, Theme::Dark).with_state(path.to_path_buf()));
                entity = Some(view.clone());
                view
            })
            .unwrap();
        cx.run_until_parked();
        (cx, window, entity.unwrap())
    }

    /// The list is written to `state.json` off the UI thread, 2 s after a
    /// change, and a window opened on the same file shows it again.
    pub fn the_inbox_survives_a_restart() {
        use aval_desktop::features::settings::store::load_state;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("desktop/state.json");
        let (mut cx, window, _) = open_with_state(&path);
        feed(&mut cx, window, ready(&[("main.t1", Live::Blocked)]));
        assert!(!path.exists(), "not before the debounce");
        cx.advance_clock(Duration::from_secs(3));
        cx.run_until_parked();
        assert_eq!(load_state(&path).inbox.unread(), 1);
        drop((cx, window));
        let (cx, _, frame) = open_with_state(&path);
        assert_eq!(unread(&cx, &frame), 1);
        assert_eq!(
            bell(&cx, &frame),
            0,
            "the bell redraws with the first roster"
        );
    }

    /// A notice whose terminal no longer exists stays; opening it says so
    /// in a toast and marks it read.
    pub fn a_notice_of_a_gone_terminal_says_so_and_is_read() {
        use aval_desktop::features::settings::store::save_inbox;
        use aval_desktop_core::inbox::Inbox;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("desktop/state.json");
        let mut inbox = Inbox::default();
        inbox.raise("main.t9", NoticeKind::Done, "aval", None, 1);
        save_inbox(&path, &inbox).unwrap();
        let (mut cx, window, frame) = open_with_state(&path);
        feed(&mut cx, window, ready(&[("main.t1", Live::Working)]));
        window
            .update(&mut cx, |view, window, cx| {
                view.act("inbox.open", window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        let titles: Vec<String> = frame.read_with(&cx, |v, _| {
            v.toasts().iter().map(|t| t.title.clone()).collect()
        });
        assert_eq!(titles, ["Ya no está ese panel"]);
        assert_eq!(unread(&cx, &frame), 0);
    }

    fn titles(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Vec<String> {
        frame.read_with(cx, |v, _| {
            v.toasts().iter().map(|t| t.title.clone()).collect()
        })
    }

    fn done_roster(n: u64) -> Workspace {
        let mut ws = ready(&[]);
        ws.agents = Roster::from_snapshot(vec![Entry {
            since: n,
            ..agent("main.t1", Live::Done, None)
        }]);
        ws
    }

    /// A finished agent raises a toast; a fourth one in a row drops the oldest.
    pub fn a_fourth_toast_drops_the_oldest() {
        let (mut cx, window, frame) = open();
        feed(&mut cx, window, ready(&[("main.t1", Live::Working)]));
        for n in 1..=4 {
            feed(&mut cx, window, done_roster(n));
            feed(&mut cx, window, ready(&[("main.t1", Live::Working)]));
            // A read notice lets the next finish count as news again.
            window
                .update(&mut cx, |view, _, cx| view.mark_all_read(cx))
                .unwrap();
        }
        let shown = frame.read_with(&cx, |v, _| v.toasts().len());
        assert_eq!(shown, 3, "at most three");
    }

    /// A toast goes after 6 s, and the pointer over it stops the clock.
    pub fn a_toast_goes_after_six_seconds_and_hover_pauses_it() {
        let (mut cx, window, frame) = open();
        feed(&mut cx, window, ready(&[("main.t1", Live::Working)]));
        feed(&mut cx, window, done_roster(1));
        assert_eq!(frame.read_with(&cx, |v, _| v.toasts().len()), 1);
        cx.advance_clock(Duration::from_secs(4));
        cx.run_until_parked();
        let id = frame.read_with(&cx, |v, _| v.toasts()[0].id);
        window
            .update(&mut cx, |view, _, cx| view.hover_toast(id, true, cx))
            .unwrap();
        cx.advance_clock(Duration::from_secs(10));
        cx.run_until_parked();
        assert_eq!(frame.read_with(&cx, |v, _| v.toasts().len()), 1, "paused");
        window
            .update(&mut cx, |view, _, cx| view.hover_toast(id, false, cx))
            .unwrap();
        cx.advance_clock(Duration::from_millis(1_900));
        cx.run_until_parked();
        assert_eq!(frame.read_with(&cx, |v, _| v.toasts().len()), 1, "2 s left");
        cx.advance_clock(Duration::from_millis(200));
        cx.run_until_parked();
        assert_eq!(frame.read_with(&cx, |v, _| v.toasts().len()), 0, "gone");
    }

    /// A toast never takes the keyboard focus, when it comes or when it goes.
    pub fn a_toast_never_takes_the_focus() {
        let (mut cx, window, frame) = open();
        feed(&mut cx, window, ready(&[("main.t1", Live::Working)]));
        window
            .update(&mut cx, |view, window, cx| {
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        let before = window
            .update(&mut cx, |_, window, cx| window.focused(cx))
            .unwrap();
        feed(&mut cx, window, done_roster(1));
        assert_eq!(titles(&cx, &frame).len(), 1);
        let during = window
            .update(&mut cx, |_, window, cx| window.focused(cx))
            .unwrap();
        assert_eq!(before, during, "the focus did not move");
        cx.advance_clock(Duration::from_secs(7));
        cx.run_until_parked();
        let after = window
            .update(&mut cx, |_, window, cx| window.focused(cx))
            .unwrap();
        assert_eq!(before, after);
    }

    /// The action of a toast shows the pane of its terminal and closes it.
    pub fn a_toast_action_shows_its_pane() {
        let (mut cx, window, frame) = open();
        feed(&mut cx, window, ready(&[("main.t2", Live::Working)]));
        let mut done = ready(&[]);
        done.agents = Roster::from_snapshot(vec![agent("main.t2", Live::Done, None)]);
        feed(&mut cx, window, done);
        let id = frame.read_with(&cx, |v, _| v.toasts()[0].id);
        window
            .update(&mut cx, |view, _, cx| view.act_toast(id, cx))
            .unwrap();
        assert_eq!(focused_pane(&cx, &frame), "main.p2");
        assert!(frame.read_with(&cx, |v, _| v.toasts().is_empty()));
    }

    /// Cmd+J focuses the pane of the oldest decision, then the next, and
    /// wraps; the title-bar pill counts them.
    pub fn command_j_focuses_the_next_decisions_pane() {
        let (mut cx, window, frame) = open();
        let ws = Workspace {
            tree: tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, window, cx| {
                view.set_workspace(ws, cx);
                // The newest first on purpose: the queue sorts oldest first.
                let items = vec![decision("main.p2", 20), decision("main.p1", 10)];
                view.set_decisions(items, 60, cx);
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        cx.run_until_parked();
        assert_eq!(focused_pane(&cx, &frame), "main.p0");
        assert_eq!(frame.read_with(&cx, |v, _| v.model.titlebar.decisions), 2);
        for want in ["main.p1", "main.p2", "main.p1"] {
            cx.simulate_keystrokes(window.into(), "cmd-j");
            cx.run_until_parked();
            assert_eq!(focused_pane(&cx, &frame), want);
        }
    }

    /// A roster entry of terminal `terminal`, in `state`, asking `msg` when blocked.
    pub(super) fn agent(terminal: &str, state: Live, msg: Option<&str>) -> Entry {
        Entry {
            terminal: terminal.into(),
            state,
            since: 1_000,
            spend_usd: None,
            prompt: msg.map(|m| Prompt {
                kind: Some(Kind::Permission),
                msg: Some(m.into()),
                tool: Some("docker prune".into()),
            }),
            exit_code: None,
        }
    }

    /// A blocked agent in the roster feeds the pill, the queue and the card
    /// with its G4 fields; once it leaves `blocked` the card reads stale.
    pub fn a_blocked_agent_in_the_roster_feeds_the_queue() {
        use aval_desktop_core::decisions::Face;
        let (mut cx, window, frame) = open();
        let with = |state, msg| Workspace {
            tree: tree(),
            agents: Roster::from_snapshot(vec![agent("main.t1", state, msg)]),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, window, cx| {
                view.set_workspace(with(Live::Blocked, Some("borrar datos")), cx);
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        assert_eq!(frame.read_with(&cx, |v, _| v.model.titlebar.decisions), 1);
        cx.simulate_keystrokes(window.into(), "cmd-j");
        cx.run_until_parked();
        assert_eq!(focused_pane(&cx, &frame), "main.p1");
        let (pane, card) = frame.read_with(&cx, |v, _| v.docked_card()).unwrap();
        assert_eq!(pane, "main.p1");
        assert_eq!(card.headline, "main quiere borrar datos");
        assert_eq!(card.tool.as_deref(), Some("docker prune"));
        window
            .update(&mut cx, |view, _, cx| {
                view.set_workspace(with(Live::Working, None), cx)
            })
            .unwrap();
        assert_eq!(frame.read_with(&cx, |v, _| v.model.titlebar.decisions), 0);
        let card = frame.read_with(&cx, |v, _| v.docked_card()).unwrap().1;
        assert_eq!(card.face, Face::Stale);
        assert_eq!(card.line.as_deref(), Some("Ya estaba respondida"));
    }

    /// "Permitir" sends the key of the choice through `send`, and only then
    /// does the receipt show; a refused send leaves the card as it was.
    pub fn allow_sends_the_key_and_shows_the_receipt() {
        use aval_desktop::features::decisions::send;
        use aval_desktop_core::decisions::{Choice, Face};
        use aval_desktop_protocol::fake::{FakeCore, Script};
        use aval_desktop_protocol::link::LinkState;
        let dir = tempfile::tempdir().unwrap();
        // One `hello` and one `send` of "1": any other call fails `finish`.
        let script = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@s", "method": "send", "params": {"id": "main.t1", "data": "MQ=="}}}
{"send": {"id": "@s", "result": {}}}
"#;
        let core =
            FakeCore::serve(dir.path(), vec![Script::parse("allow", script).unwrap()]).unwrap();
        let guard = Guard {
            answerer: Some(send::over(core.socket().to_path_buf())),
            ..Guard::default()
        };
        let (mut cx, window, frame) = open_with(guard);
        let ws = Workspace {
            link: LinkState::Ready,
            tree: tree(),
            agents: Roster::from_snapshot(vec![agent("main.t1", Live::Blocked, None)]),
        };
        window
            .update(&mut cx, |view, window, cx| {
                view.set_workspace(ws, cx);
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "cmd-j");
        cx.run_until_parked();
        let card = frame.read_with(&cx, |v, _| v.docked_card()).unwrap().1;
        assert!(
            card.buttons.iter().all(|b| b.enabled),
            "a ready link turns them on"
        );
        window
            .update(&mut cx, |view, _, cx| view.answer(Choice::Once, cx))
            .unwrap();
        cx.run_until_parked();
        let card = frame.read_with(&cx, |v, _| v.docked_card()).unwrap().1;
        assert_eq!(card.face, Face::Receipt { ok: true });
        assert_eq!(card.line.as_deref(), Some("Permitido una vez"));
        cx.advance_clock(Duration::from_secs(4));
        cx.run_until_parked();
        assert!(
            frame.read_with(&cx, |v, _| v.docked_card().is_none()),
            "closes after 3 s"
        );
        core.finish().unwrap();
    }

    /// A core that refuses the key: no receipt, the card keeps asking.
    pub fn a_refused_answer_leaves_the_card_pending() {
        use aval_desktop_core::decisions::{Choice, Face};
        use aval_desktop_protocol::link::LinkState;
        let guard = Guard {
            answerer: Some(Box::new(|executor, _, _| {
                executor.spawn(async { Err("not_running".to_string()) })
            })),
            ..Guard::default()
        };
        let (mut cx, window, frame) = open_with(guard);
        let ws = Workspace {
            link: LinkState::Ready,
            tree: tree(),
            agents: Roster::from_snapshot(vec![agent("main.t1", Live::Blocked, None)]),
        };
        window
            .update(&mut cx, |view, window, cx| {
                view.set_workspace(ws, cx);
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "cmd-j");
        cx.run_until_parked();
        window
            .update(&mut cx, |view, _, cx| view.answer(Choice::Deny, cx))
            .unwrap();
        cx.run_until_parked();
        let card = frame.read_with(&cx, |v, _| v.docked_card()).unwrap().1;
        assert_eq!(card.face, Face::Pending);
    }

    /// Cmd+J docks the card of the pane it focuses; the answers are off, a
    /// press changes nothing, a lost connection reads "Reconectando…" and an
    /// agent that left `blocked` turns the card stale.
    pub fn the_docked_card_keeps_its_answers_off_and_follows_the_agent() {
        use aval_desktop_core::decisions::{Choice, Face};
        let (mut cx, window, frame) = open();
        let ws = Workspace {
            tree: tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, window, cx| {
                view.set_workspace(ws, cx);
                view.set_decisions(vec![decision("main.p1", 10)], 60, cx);
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        assert!(frame.read_with(&cx, |v, _| v.docked_card().is_none()));
        cx.simulate_keystrokes(window.into(), "cmd-j");
        cx.run_until_parked();
        let (pane, card) = frame.read_with(&cx, |v, _| v.docked_card()).unwrap();
        assert_eq!(pane, "main.p1");
        assert_eq!(card.face, Face::Pending);
        assert_eq!(card.buttons.len(), 3);
        assert!(card.buttons.iter().all(|b| !b.enabled));
        window
            .update(&mut cx, |view, _, cx| view.answer(Choice::Once, cx))
            .unwrap();
        let card = frame.read_with(&cx, |v, _| v.docked_card()).unwrap().1;
        assert_eq!(card.face, Face::Pending, "no receipt without a send");
        window
            .update(&mut cx, |view, _, cx| view.set_core_connected(false, cx))
            .unwrap();
        let card = frame.read_with(&cx, |v, _| v.docked_card()).unwrap().1;
        assert_eq!(card.status.as_deref(), Some("Reconectando…"));
        window
            .update(&mut cx, |view, _, cx| {
                view.set_decisions(Vec::new(), 70, cx)
            })
            .unwrap();
        let card = frame.read_with(&cx, |v, _| v.docked_card()).unwrap().1;
        assert_eq!(card.face, Face::Stale);
        assert_eq!(card.line.as_deref(), Some("Ya estaba respondida"));
        window
            .update(&mut cx, |view, _, cx| {
                view.set_decisions(Vec::new(), 73, cx)
            })
            .unwrap();
        assert!(frame.read_with(&cx, |v, _| v.docked_card().is_none()));
    }

    struct Tinted;
    impl gpui::Render for Tinted {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            use gpui::prelude::*;
            gpui::div()
                .size_full()
                .text_color(gpui::rgb(0xff0000))
                .child(aval_desktop::assets::Icon::Search.view(22.))
        }
    }

    /// GPUI draws no SVG without a colour of its own.
    pub fn an_icon_takes_the_color_of_its_parent() {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(aval_desktop::assets::Assets),
        );
        let window = cx
            .open_offscreen_window(size(px(40.), px(40.)), |_, cx| cx.new(|_| Tinted))
            .unwrap();
        cx.run_until_parked();
        let shot = cx.capture_screenshot(window.into()).unwrap();
        assert!(
            shot.pixels().any(|p| p.0[0] > 200 && p.0[1] < 50),
            "the icon is not drawn"
        );
    }

    /// The queue hangs under the title-bar pill, at the board's top and right
    /// offsets, and draws no scrim over the rest of the window.
    pub fn the_queue_hangs_under_the_pill_without_a_scrim() {
        use aval_desktop::features::decisions::queue::{ANCHOR_RIGHT, ANCHOR_TOP, WIDTH};
        use aval_desktop::theme::colors::DARK;
        let (mut cx, window, _) = open_sized(960., 645.);
        let shot = |cx: &mut VisualTestAppContext| cx.capture_screenshot(window.into()).unwrap();
        let before = shot(&mut cx);
        let ws = Workspace {
            tree: tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, window, cx| {
                view.set_workspace(ws, cx);
                let items = vec![decision("main.p2", 20), decision("main.p1", 10)];
                view.set_decisions(items, 60, cx);
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
                view.show_queue(window, cx);
            })
            .unwrap();
        cx.run_until_parked();
        let after = shot(&mut cx);
        let raised = |image: &image::RgbaImage, x: f32, y: f32| {
            let p = image.get_pixel(x as u32, y as u32);
            let want =
                [DARK.raised.r, DARK.raised.g, DARK.raised.b].map(|v| (v * 255.).round() as u8);
            p.0[..3] == want
        };
        let left = 960. - ANCHOR_RIGHT - WIDTH;
        // The title row's empty middle, then just left of the panel and just above it.
        assert!(
            raised(&after, left + WIDTH / 2., ANCHOR_TOP + 14.),
            "panel under the pill"
        );
        assert!(
            !raised(&after, left - 8., ANCHOR_TOP + 14.),
            "left of the panel"
        );
        assert!(
            !raised(&after, left + WIDTH / 2., ANCHOR_TOP - 4.),
            "above the panel"
        );
        assert_eq!(
            after.get_pixel(40, 400),
            before.get_pixel(40, 400),
            "no scrim over the sidebar"
        );
    }

    /// The queue opens over the scrim; Esc closes it; Down then Enter picks
    /// the second row, the newer decision, and focuses its pane.
    pub fn the_queue_lists_oldest_first_and_picks_a_pane() {
        let (mut cx, window, frame) = open();
        let ws = Workspace {
            tree: tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, window, cx| {
                view.set_workspace(ws, cx);
                let items = vec![decision("main.p2", 20), decision("main.p1", 10)];
                view.set_decisions(items, 60, cx);
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
                view.show_queue(window, cx);
            })
            .unwrap();
        cx.run_until_parked();
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()), "open");
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()), "Esc closes");
        window
            .update(&mut cx, |view, window, cx| view.show_queue(window, cx))
            .unwrap();
        cx.run_until_parked();
        cx.simulate_keystrokes(window.into(), "down enter");
        cx.run_until_parked();
        assert!(
            !frame.read_with(&cx, |v, _| v.dialog_open()),
            "a pick closes"
        );
        assert_eq!(focused_pane(&cx, &frame), "main.p2");
    }

    fn listed(id: &str, parent: Option<&str>) -> Listed {
        Listed {
            id: id.into(),
            command: vec!["zsh".into()],
            cwd: "/".into(),
            state: State::Alive,
            exit_code: 0,
            parent: parent.map(String::from),
            workspace: None,
        }
    }

    /// A guard whose core runs `ls` and `agents`; `stopped` collects what it kills.
    fn guard(
        ls: Vec<Listed>,
        agents: Vec<(&str, AgentState)>,
        stopped: &Rc<RefCell<Vec<String>>>,
    ) -> Guard {
        let agents: Vec<(String, AgentState)> = agents
            .into_iter()
            .map(|(t, s)| (t.to_string(), s))
            .collect();
        let seen = stopped.clone();
        Guard {
            probe: Some(blocking(move || {
                Some(Running {
                    ls: ls.clone(),
                    agents: agents
                        .iter()
                        .map(|(terminal, state)| Agent {
                            terminal: terminal.clone(),
                            state: *state,
                        })
                        .collect(),
                })
            })),
            stopper: Some(Box::new(move |ids| {
                seen.borrow_mut().extend_from_slice(ids)
            })),
            ..Guard::default()
        }
    }

    /// `guard` plus a core that records what it is asked to reopen; `there`
    /// says which folders exist.
    fn reopening(
        mut guard: Guard,
        ran: &Rc<RefCell<Vec<Reopen>>>,
        there: &Rc<RefCell<Vec<String>>>,
    ) -> Guard {
        let seen = ran.clone();
        let folders = there.clone();
        guard.runner = Some(Box::new(move |plan| seen.borrow_mut().push(plan.clone())));
        guard.exists = Some(Box::new(move |path| {
            folders.borrow().iter().any(|f| f == path)
        }));
        guard
    }

    /// A tree whose pane `main.p1` runs in `/gone`; the others are in `/`.
    fn gone_tree() -> Tree {
        let mut tree = tree();
        let panes = &mut tree.workspaces[0].tabs[0].panes;
        panes.get_mut("main.p1").unwrap().cwd = "/gone".into();
        tree
    }

    /// Stops the working agent of `main.p1`: it lands on the closed stack.
    fn close_the_working_pane(
        cx: &mut VisualTestAppContext,
        window: WindowHandle<FrameView>,
        tree: Tree,
    ) {
        let ws = Workspace {
            tree,
            ..Workspace::default()
        };
        window
            .update(cx, |view, window, cx| {
                view.set_workspace(ws, cx);
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
                view.guard_close("main.p1", window, cx);
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, window, cx| {
                view.dialog_activate("stop", window, cx);
            })
            .unwrap();
        cx.run_until_parked();
    }

    fn working() -> Guard {
        guard(
            vec![listed("main.t1", None)],
            vec![("main.t1", AgentState::Working)],
            &Rc::default(),
        )
    }

    fn folders(list: &[&str]) -> Rc<RefCell<Vec<String>>> {
        Rc::new(RefCell::new(list.iter().map(|s| s.to_string()).collect()))
    }

    /// A stopped agent pane can come back: a notice offers it, Cmd+Alt+T runs
    /// it in a new terminal of its workspace, and nothing is left to reopen.
    pub fn a_closed_pane_reopens_with_the_shortcut() {
        let (ran, there) = (Rc::default(), folders(&["/"]));
        let (mut cx, window, frame) = open_with(reopening(working(), &ran, &there));
        assert!(!frame.read_with(&cx, |v, _| v.can_reopen()), "none yet");
        close_the_working_pane(&mut cx, window, tree());
        assert!(frame.read_with(&cx, |v, _| v.can_reopen()));
        assert_eq!(
            frame.read_with(&cx, |v, _| v.notice()).as_deref(),
            Some("Se cerró zsh")
        );
        cx.simulate_keystrokes(window.into(), "cmd-alt-t");
        cx.run_until_parked();
        assert_eq!(
            *ran.borrow(),
            [Reopen::Terminal {
                workspace: "aval".into(),
                command: vec!["zsh".into()],
                cwd: "/".into(),
            }]
        );
        assert!(!frame.read_with(&cx, |v, _| v.can_reopen()));
        assert_eq!(frame.read_with(&cx, |v, _| v.notice()), None);
    }

    /// The notice goes after six seconds; the pane stays reopenable.
    pub fn the_notice_goes_after_six_seconds() {
        let (ran, there) = (Rc::default(), folders(&["/"]));
        let (mut cx, window, frame) = open_with(reopening(working(), &ran, &there));
        close_the_working_pane(&mut cx, window, tree());
        cx.advance_clock(Duration::from_secs(5));
        assert!(frame.read_with(&cx, |v, _| v.notice()).is_some(), "at 5 s");
        cx.advance_clock(Duration::from_secs(2));
        assert_eq!(frame.read_with(&cx, |v, _| v.notice()), None, "at 7 s");
        assert!(frame.read_with(&cx, |v, _| v.can_reopen()));
    }

    /// A pane whose folder is gone asks instead of opening: Retry opens it
    /// once the folder is back.
    pub fn a_missing_folder_asks_before_reopening() {
        let (ran, there) = (Rc::default(), folders(&["/"]));
        let (mut cx, window, frame) = open_with(reopening(working(), &ran, &there));
        close_the_working_pane(&mut cx, window, gone_tree());
        cx.simulate_keystrokes(window.into(), "cmd-alt-t");
        cx.run_until_parked();
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()), "the card");
        assert!(
            ran.borrow().is_empty(),
            "nothing opened in a missing folder"
        );
        // Still missing: retry asks again.
        window
            .update(&mut cx, |view, window, cx| {
                view.dialog_activate("retry", window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()), "asks again");
        there.borrow_mut().push("/gone".into());
        window
            .update(&mut cx, |view, window, cx| {
                view.dialog_activate("retry", window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
        assert!(matches!(&ran.borrow()[..], [Reopen::Terminal { cwd, .. }] if cwd == "/gone"));
    }

    /// "Nueva conversación en el espacio de trabajo" opens in a folder the
    /// workspace still has.
    pub fn the_card_opens_a_new_one_in_the_workspace_folder() {
        let (ran, there) = (Rc::default(), folders(&["/"]));
        let (mut cx, window, frame) = open_with(reopening(working(), &ran, &there));
        close_the_working_pane(&mut cx, window, gone_tree());
        cx.simulate_keystrokes(window.into(), "cmd-alt-t");
        cx.run_until_parked();
        window
            .update(&mut cx, |view, window, cx| {
                view.dialog_activate("new", window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
        assert!(matches!(&ran.borrow()[..], [Reopen::Terminal { cwd, .. }] if cwd == "/"));
    }

    fn pill_label(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Option<String> {
        frame.read_with(cx, |v, _| v.model.titlebar.update.clone().map(|p| p.label))
    }

    /// The button follows the machine: nothing, then Actualizar, the progress
    /// and Reiniciar. A version that is not newer shows nothing.
    pub fn the_update_button_follows_the_machine() {
        let (mut cx, window, frame) = open();
        let feed = |cx: &mut VisualTestAppContext, event: UpdateEvent| {
            window
                .update(cx, |view, _, cx| view.update_event(event, cx))
                .unwrap();
        };
        feed(&mut cx, UpdateEvent::Checked(Ok("0.5.2".into())));
        assert_eq!(pill_label(&cx, &frame), None, "up to date");
        feed(&mut cx, UpdateEvent::Checked(Ok("0.6.0".into())));
        assert_eq!(pill_label(&cx, &frame).as_deref(), Some("Actualizar"));
        feed(&mut cx, UpdateEvent::Start);
        feed(&mut cx, UpdateEvent::Progress(62));
        assert_eq!(
            pill_label(&cx, &frame).as_deref(),
            Some("Actualizando… 62 %")
        );
        feed(&mut cx, UpdateEvent::Progress(100));
        let sums = "abc  app.tar.gz".to_string();
        feed(
            &mut cx,
            UpdateEvent::Downloaded {
                asset: "app.tar.gz".into(),
                sha256: "abc".into(),
                sums,
            },
        );
        feed(&mut cx, UpdateEvent::Installed);
        assert_eq!(
            pill_label(&cx, &frame).as_deref(),
            Some("Reiniciar para actualizar")
        );
    }

    /// Ajustes > App buttons: Actualizar ahora downloads, Omitir hides the version
    /// for good, Buscar actualizaciones asks the feed again.
    pub fn the_app_section_buttons_step_the_machine() {
        let (mut cx, window, frame) = open();
        let act = |cx: &mut VisualTestAppContext, action| {
            window
                .update(cx, |view, window, cx| {
                    view.update_action(action, window, cx)
                })
                .unwrap();
        };
        let feed = |cx: &mut VisualTestAppContext, event: UpdateEvent| {
            window
                .update(cx, |view, _, cx| view.update_event(event, cx))
                .unwrap();
        };
        feed(&mut cx, UpdateEvent::Checked(Ok("0.6.0".into())));
        act(&mut cx, UpdateAction::Start);
        assert_eq!(
            pill_label(&cx, &frame).as_deref(),
            Some("Actualizando… 0 %")
        );
        let (mut cx, window, frame) = open();
        let skip = |cx: &mut VisualTestAppContext| {
            window
                .update(cx, |view, window, cx| {
                    view.update_event(UpdateEvent::Checked(Ok("0.6.0".into())), cx);
                    view.update_action(UpdateAction::Skip, window, cx)
                })
                .unwrap();
        };
        skip(&mut cx);
        assert_eq!(pill_label(&cx, &frame), None, "skipped: no button");
        window
            .update(&mut cx, |view, _, cx| {
                view.update_event(UpdateEvent::Checked(Ok("0.6.0".into())), cx)
            })
            .unwrap();
        assert_eq!(
            pill_label(&cx, &frame),
            None,
            "still skipped on a new check"
        );
        window
            .update(&mut cx, |view, window, cx| {
                view.update_action(UpdateAction::Check, window, cx)
            })
            .unwrap();
        assert_eq!(
            pill_label(&cx, &frame),
            None,
            "the stub feed has nothing newer"
        );
    }

    /// With no updater wired a check asks nobody and shows nothing.
    pub fn without_an_updater_a_check_changes_nothing() {
        let (mut cx, window, frame) = open();
        window
            .update(&mut cx, |view, _, cx| view.check_update(cx))
            .unwrap();
        assert_eq!(pill_label(&cx, &frame), None);
    }

    /// A window opened over a live updater and a local fake feed: the startup
    /// check shows the button, Omitir hides it and writes `state.json`, and a
    /// window opened again over the same file keeps it hidden.
    pub fn a_live_updater_shows_the_pill_and_remembers_a_skip() {
        use crate::support::http::{Reply, serve};
        use aval_desktop::features::app_life::feed::Feed;
        use aval_desktop::features::app_life::updater::Updater;
        use aval_desktop::features::settings::store::load_state;

        let release = r#"{"tag_name":"v0.6.0","assets":[
          {"name":"SHA256SUMS","size":9},
          {"name":"aval-desktop-0.6.0-macos-arm64.tar.gz","size":9}]}"#;
        let api = serve(std::collections::HashMap::from([(
            "/repos/o/r/releases/latest".to_string(),
            Reply::Ok(release.as_bytes().to_vec()),
        )]));
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state.json");
        let updater = || {
            let feed = Feed {
                api: api.clone(),
                repo: "https://github.com/o/r".into(),
                timeout_secs: 5,
            };
            Updater::new(feed, Some(state.clone()), None, false)
        };
        let open_over = |updater: Updater| {
            let mut cx = VisualTestAppContext::with_asset_source(
                gpui_platform::current_platform(false),
                Arc::new(NoAssets),
            );
            cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
            let mut entity = None;
            let window = cx
                .open_offscreen_window(size(px(1280.), px(820.)), |_, cx| {
                    let model = FrameModel::new(&Workspace::default(), None, None);
                    let view = cx.new(|_| {
                        FrameView::new(model, Theme::Dark)
                            .with_version("0.5.2")
                            .with_updater(updater)
                    });
                    entity = Some(view.clone());
                    view
                })
                .unwrap();
            cx.run_until_parked();
            (cx, window, entity.unwrap())
        };

        let (mut cx, window, frame) = open_over(updater());
        window
            .update(&mut cx, |view, _, cx| view.check_update(cx))
            .unwrap();
        // The check runs on its own thread: wait for its answer.
        for _ in 0..100 {
            cx.run_until_parked();
            if pill_label(&cx, &frame).is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(pill_label(&cx, &frame).as_deref(), Some("Actualizar"));
        window
            .update(&mut cx, |view, window, cx| {
                view.update_action(UpdateAction::Skip, window, cx)
            })
            .unwrap();
        assert_eq!(pill_label(&cx, &frame), None, "skipped");
        assert_eq!(load_state(&state).skipped_version.as_deref(), Some("0.6.0"));

        let (mut cx, window, frame) = open_over(updater());
        window
            .update(&mut cx, |view, _, cx| {
                view.update_event(UpdateEvent::Checked(Ok("0.6.0".into())), cx)
            })
            .unwrap();
        assert_eq!(
            pill_label(&cx, &frame),
            None,
            "still skipped after a restart"
        );
    }

    /// Restarting asks like quitting does when work runs; the primary restarts.
    pub fn restarting_with_work_running_asks_first() {
        let stopped = Rc::default();
        let running = guard(
            vec![listed("t1", None)],
            vec![("t1", AgentState::Working)],
            &stopped,
        );
        let (mut cx, window, frame) = open_with(running);
        let may = window
            .update(&mut cx, |view, window, cx| view.restart(window, cx))
            .unwrap();
        cx.run_until_parked();
        assert!(!may, "asks first");
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()));
        let done = window
            .update(&mut cx, |view, window, cx| {
                view.dialog_activate("quit", window, cx)
            })
            .unwrap();
        assert_eq!(done, Done::Restart);
        assert!(stopped.borrow().is_empty(), "restarting kills nothing");
    }

    /// With nothing running a restart needs no dialog.
    pub fn restarting_with_nothing_running_needs_no_dialog() {
        let (mut cx, window, frame) = open_with(guard(Vec::new(), Vec::new(), &Rc::default()));
        let may = window
            .update(&mut cx, |view, window, cx| {
                view.settle_restart(Found::Known(Running::default()), window, cx)
            })
            .unwrap();
        assert!(may);
        window
            .update(&mut cx, |view, window, cx| view.restart(window, cx))
            .unwrap();
        cx.run_until_parked();
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
    }

    /// Nothing running: the app may quit with no dialog.
    pub fn quit_with_nothing_running_needs_no_dialog() {
        let stopped = Rc::default();
        let (mut cx, window, frame) = open_with(guard(Vec::new(), Vec::new(), &stopped));
        let may = window
            .update(&mut cx, |view, window, cx| {
                view.settle_quit(Found::Known(Running::default()), window, cx)
            })
            .unwrap();
        assert!(may, "nothing to protect");
        let unreachable = window
            .update(&mut cx, |view, window, cx| {
                view.settle_quit(Found::Unreachable, window, cx)
            })
            .unwrap();
        assert!(unreachable, "no core, nothing to protect");
        window
            .update(&mut cx, |view, window, cx| view.guard_quit(window, cx))
            .unwrap();
        cx.run_until_parked();
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
    }

    /// A working agent: the dialog opens, Enter runs nothing, Esc keeps the app.
    pub fn quit_with_a_working_agent_asks_and_enter_does_not_quit() {
        let stopped = Rc::default();
        let running = guard(
            vec![listed("t1", None)],
            vec![("t1", AgentState::Working)],
            &stopped,
        );
        let (mut cx, window, frame) = open_with(running);
        window
            .update(&mut cx, |view, window, cx| {
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        let may = window
            .update(&mut cx, |view, window, cx| view.guard_quit(window, cx))
            .unwrap();
        cx.run_until_parked();
        assert!(!may, "the dialog asks first");
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()));
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        assert!(
            frame.read_with(&cx, |v, _| v.dialog_open()),
            "Enter is safe"
        );
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
        assert!(stopped.borrow().is_empty(), "quitting kills nothing");
    }

    /// Confirming the quit dialog quits and kills nothing: core keeps running.
    pub fn confirming_quit_quits_without_killing() {
        let stopped = Rc::default();
        let running = guard(
            vec![listed("t1", None)],
            vec![("t1", AgentState::Blocked)],
            &stopped,
        );
        let (mut cx, window, _) = open_with(running);
        window
            .update(&mut cx, |view, window, cx| view.guard_quit(window, cx))
            .unwrap();
        cx.run_until_parked();
        let done = window
            .update(&mut cx, |view, window, cx| {
                view.dialog_activate("quit", window, cx)
            })
            .unwrap();
        assert_eq!(done, Done::Quit);
        assert!(stopped.borrow().is_empty());
    }

    /// A working agent's pane asks, and "Detener y cerrar" kills its terminal.
    pub fn closing_a_working_pane_asks_and_stop_kills_its_terminal() {
        let stopped = Rc::default();
        let running = guard(
            vec![listed("main.t1", None)],
            vec![("main.t1", AgentState::Working)],
            &stopped,
        );
        let (mut cx, window, frame) = open_with(running);
        let ws = Workspace {
            tree: tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
            .unwrap();
        window
            .update(&mut cx, |view, window, cx| {
                view.guard_close("main.p1", window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()), "asks first");
        let done = window
            .update(&mut cx, |view, window, cx| {
                view.dialog_activate("stop", window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        assert_eq!(done, Done::Stopped);
        assert_eq!(*stopped.borrow(), ["main.t1"]);
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()), "closed");
    }

    /// An idle agent closes with no dialog and no kill.
    pub fn closing_an_idle_agent_pane_needs_no_dialog() {
        let stopped = Rc::default();
        let running = guard(
            vec![listed("main.t1", None)],
            vec![("main.t1", AgentState::Idle)],
            &stopped,
        );
        let (mut cx, window, frame) = open_with(running);
        let ws = Workspace {
            tree: tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
            .unwrap();
        window
            .update(&mut cx, |view, window, cx| {
                view.guard_close("main.p1", window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
        assert!(stopped.borrow().is_empty());
    }

    /// A guard whose core records each call and answers from `replies`, then `Done`.
    fn calling(replies: Vec<Reply>) -> (Guard, Arc<Mutex<Vec<Cmd>>>) {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let log = sent.clone();
        let queue = Mutex::new(VecDeque::from(replies));
        let guard = Guard {
            caller: Some(commands::blocking(move |cmd| {
                log.lock().unwrap().push(cmd);
                queue.lock().unwrap().pop_front().unwrap_or(Reply::Done)
            })),
            ..Guard::default()
        };
        (guard, sent)
    }

    fn model_tree() -> Tree {
        Tree {
            model: true,
            ..tree()
        }
    }

    /// Opens a window on core's model with `guard`, the first pane focused.
    fn on_model(
        guard: Guard,
    ) -> (
        VisualTestAppContext,
        WindowHandle<FrameView>,
        Entity<FrameView>,
    ) {
        let (mut cx, window, frame) = open_with(guard);
        let ws = Workspace {
            tree: model_tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
            .unwrap();
        (cx, window, frame)
    }

    fn act(cx: &mut VisualTestAppContext, window: WindowHandle<FrameView>, id: &'static str) {
        window
            .update(cx, |view, window, cx| view.act(id, window, cx))
            .unwrap();
        cx.run_until_parked();
    }

    /// Split, new tab, new space and resize ask core for what they say, from the
    /// focused pane's folder, and start the terminal where the app restarts it.
    pub fn the_model_actions_send_their_calls() {
        let (guard, sent) = calling(vec![]);
        let (mut cx, window, _) = on_model(guard);
        act(&mut cx, window, "pane.split_right");
        act(&mut cx, window, "pane.split_down");
        act(&mut cx, window, "pane.resize_right");
        act(&mut cx, window, "tab.new");
        assert_eq!(
            *sent.lock().unwrap(),
            [
                Cmd::Split {
                    pane: "main.p0".into(),
                    dir: Dir::Row,
                    cwd: "/".into(),
                    size: None,
                },
                Cmd::Split {
                    pane: "main.p0".into(),
                    dir: Dir::Column,
                    cwd: "/".into(),
                    size: None,
                },
                Cmd::Resize {
                    pane: "main.p0".into(),
                    dir: Dir::Row,
                    delta: 50,
                },
                Cmd::NewTab {
                    workspace: "aval".into(),
                    cwd: "/".into(),
                    size: None,
                },
            ]
        );
    }

    /// An older core has no model: the same keys send nothing.
    pub fn without_the_model_the_actions_send_nothing() {
        let (guard, sent) = calling(vec![]);
        let (mut cx, window, _) = open_with(guard);
        let ws = Workspace {
            tree: tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
            .unwrap();
        act(&mut cx, window, "pane.split_right");
        act(&mut cx, window, "tab.new");
        assert!(sent.lock().unwrap().is_empty());
    }

    /// `has_children` asks; "stop" retries the close with `children`.
    pub fn a_close_with_children_asks_then_retries_with_children() {
        let (guard, sent) = calling(vec![Reply::HasChildren]);
        let (mut cx, window, frame) = on_model(guard);
        act(&mut cx, window, "pane.close");
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()), "asks first");
        window
            .update(&mut cx, |view, window, cx| {
                view.dialog_activate("stop", window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        assert_eq!(
            *sent.lock().unwrap(),
            [
                Cmd::Close {
                    pane: "main.p0".into(),
                    children: false,
                },
                Cmd::Close {
                    pane: "main.p0".into(),
                    children: true,
                },
            ]
        );
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
    }

    /// A new space is empty, so it gets its first tab.
    pub fn a_new_space_gets_its_first_tab() {
        let (guard, sent) = calling(vec![Reply::Space("w2".into())]);
        let (mut cx, window, _) = on_model(guard);
        act(&mut cx, window, "space.new");
        assert_eq!(
            *sent.lock().unwrap(),
            [
                Cmd::NewSpace {
                    name: "Espacio 2".into()
                },
                Cmd::NewTab {
                    workspace: "w2".into(),
                    cwd: "/".into(),
                    size: None,
                },
            ]
        );
    }

    // Window shell: the empty state, the start folder, the panels and the help.

    fn empty_workspace(spaces: Vec<Space>) -> Workspace {
        use aval_desktop_protocol::link::LinkState;
        Workspace {
            link: LinkState::Ready,
            tree: Tree::from_model(spaces),
            agents: Roster::default(),
        }
    }

    fn open_empty(
        spaces: Vec<Space>,
        guard: Guard,
    ) -> (
        VisualTestAppContext,
        WindowHandle<FrameView>,
        Entity<FrameView>,
    ) {
        let (mut cx, window, frame) = open_with(guard);
        window
            .update(&mut cx, |view, _, cx| {
                view.set_workspace(empty_workspace(spaces), cx)
            })
            .unwrap();
        cx.run_until_parked();
        (cx, window, frame)
    }

    fn bare_space(id: &str) -> Space {
        Space {
            id: id.into(),
            name: id.into(),
            tabs: vec![],
        }
    }

    /// No space: the main area asks for one; a space with no tab asks for a
    /// terminal; a tab draws its panes.
    pub fn an_empty_window_says_what_to_do() {
        use aval_desktop_core::shell::Empty;
        let (cx, _, frame) = open_empty(vec![], Guard::default());
        assert_eq!(
            frame.read_with(&cx, |v, _| v.model.empty),
            Some(Empty::NoSpace)
        );
        let (cx, _, frame) = open_empty(vec![bare_space("a")], Guard::default());
        assert_eq!(
            frame.read_with(&cx, |v, _| v.model.empty),
            Some(Empty::NoTab)
        );
        assert_eq!(
            frame.read_with(&cx, |v, _| v.model.space.clone()),
            Some("a".into()),
            "a new terminal has a space to go to"
        );
        let (cx, _, frame) = open_empty(model_tree().workspaces, Guard::default());
        assert_eq!(frame.read_with(&cx, |v, _| v.model.empty), None);
    }

    /// Cmd-T with no space makes the space first, then its terminal, in HOME.
    pub fn tab_new_with_no_space_makes_a_space_first() {
        let (guard, sent) = calling(vec![Reply::Space("w1".into())]);
        let (mut cx, window, _) = open_empty(vec![], guard);
        window
            .update(&mut cx, |view, _, _| {
                // The window is built with `with_home`; this test sets it after.
                view.set_home(Some("/srv/me".into()));
            })
            .unwrap();
        act(&mut cx, window, "tab.new");
        assert_eq!(
            *sent.lock().unwrap(),
            [
                Cmd::NewSpace {
                    name: "Espacio 1".into()
                },
                Cmd::NewTab {
                    workspace: "w1".into(),
                    cwd: "/srv/me".into(),
                    size: None,
                },
            ]
        );
    }

    /// A space with no tab gets its terminal from Cmd-T, in HOME.
    pub fn a_space_without_a_tab_gets_a_terminal_in_home() {
        let (guard, sent) = calling(vec![]);
        let (mut cx, window, _) = open_empty(vec![bare_space("a")], guard);
        window
            .update(&mut cx, |view, _, _| {
                view.set_home(Some("/srv/me".into()));
            })
            .unwrap();
        act(&mut cx, window, "tab.new");
        assert_eq!(
            *sent.lock().unwrap(),
            [Cmd::NewTab {
                workspace: "a".into(),
                cwd: "/srv/me".into(),
                size: None,
            }]
        );
    }

    /// The sidebar and the right panel toggle from their keys, and a window
    /// opened on the same state file shows them as they were left.
    pub fn the_sidebar_and_right_panel_toggle_and_persist() {
        use aval_desktop::features::settings::store::load_state;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("desktop/state.json");
        let (mut cx, window, frame) = open_with_state(&path);
        assert!(frame.read_with(&cx, |v, _| v.sidebar_shown()));
        assert!(!frame.read_with(&cx, |v, _| v.right_panel_open()));
        act(&mut cx, window, "layout.toggle_sidebar");
        act(&mut cx, window, "layout.toggle_right");
        assert!(!frame.read_with(&cx, |v, _| v.sidebar_shown()));
        assert!(frame.read_with(&cx, |v, _| v.right_panel_open()));
        cx.advance_clock(Duration::from_secs(3));
        cx.run_until_parked();
        let chrome = load_state(&path).chrome;
        assert!(chrome.sidebar_hidden && chrome.right_open);
        drop((cx, window, frame));
        let (cx, _, frame) = open_with_state(&path);
        assert!(!frame.read_with(&cx, |v, _| v.sidebar_shown()));
        assert!(frame.read_with(&cx, |v, _| v.right_panel_open()));
    }

    /// Toggling twice shows the sidebar again.
    pub fn the_sidebar_comes_back_with_a_second_toggle() {
        let (mut cx, window, frame) = open();
        act(&mut cx, window, "layout.toggle_sidebar");
        act(&mut cx, window, "layout.toggle_sidebar");
        assert!(frame.read_with(&cx, |v, _| v.sidebar_shown()));
    }

    /// Cmd-/ opens the shortcuts; Esc closes them and the frame has the focus.
    pub fn help_opens_with_the_key_and_esc_returns_the_focus() {
        let (mut cx, window, frame) = open();
        window
            .update(&mut cx, |view, window, cx| {
                let focus = view.opener_focus(cx);
                window.focus(&focus, cx);
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "cmd-/");
        cx.run_until_parked();
        assert!(frame.read_with(&cx, |v, _| v.help_open()), "the help shows");
        let on_frame = |cx: &mut VisualTestAppContext| {
            window
                .update(cx, |view, window, cx| {
                    view.opener_focus(cx).is_focused(window)
                })
                .unwrap()
        };
        assert!(!on_frame(&mut cx), "the help holds the focus");
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        assert!(!frame.read_with(&cx, |v, _| v.help_open()), "Esc closes it");
        assert!(on_frame(&mut cx), "the frame has the focus back");
    }

    /// The calls the review view makes on its own connection, then the watch's.
    const REVIEW_OPEN: &str = r#"
{"recv": {"id": "@hello", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@d", "method": "review.diff", "params": {"cwd": "/"}}}
{"send": {"id": "@d", "result": {"root": "/", "branch": "main", "files": [{"path": "a.rs", "status": "M", "add": 1, "del": 0}]}}}
{"recv": {"id": "@ls", "method": "review.ls", "params": {"cwd": "/"}}}
{"send": {"id": "@ls", "result": []}}
{"recv": {"id": "@r", "method": "review.diff", "params": {"cwd": "/", "path": "a.rs"}}}
{"send": {"id": "@r", "result": {"root": "/", "branch": "main", "files": [{"path": "a.rs", "status": "M", "add": 1, "del": 0, "rows": [{"kind": "@", "text": "@@ -1 +1,2 @@"}, {"kind": "+", "new": 2, "text": "x"}]}]}}}
{"recv": {"id": "@ag", "method": "agents"}}
{"send": {"id": "@ag", "result": []}}
"#;

    /// One more look at the diff: a second file shows up.
    const REVIEW_POLL: &str = r#"
{"recv": {"id": "@d2", "method": "review.diff", "params": {"cwd": "/"}}}
{"send": {"id": "@d2", "result": {"root": "/", "branch": "main", "files": [{"path": "a.rs", "status": "M", "add": 1, "del": 0}, {"path": "b.rs", "status": "A", "add": 3, "del": 0}]}}}
{"recv": {"id": "@r2", "method": "review.diff", "params": {"cwd": "/", "path": "a.rs"}}}
{"send": {"id": "@r2", "result": {"root": "/", "branch": "main", "files": [{"path": "a.rs", "status": "M", "add": 1, "del": 0, "rows": []}]}}}
"#;

    const WATCH_OK: &str = r#"
{"recv": {"id": "@hello", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@sub", "method": "subscribe"}}
{"send": {"id": "@sub", "result": {}}}
{"recv": {"id": "@watch", "method": "review.watch", "params": {"cwd": "/"}}}
{"send": {"id": "@watch", "result": {}}}
{"recv": {"id": "@unwatch", "method": "review.unwatch", "params": {"cwd": "/"}}}
"#;

    const WATCH_REFUSED: &str = r#"
{"recv": {"id": "@hello", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@sub", "method": "subscribe"}}
{"send": {"id": "@sub", "result": {}}}
{"recv": {"id": "@watch", "method": "review.watch"}}
{"send": {"id": "@watch", "error": {"code": "bad_request", "message": "unknown method"}}}
"#;

    /// A window whose review talks to a fake core playing `scripts`, one per connection.
    fn reviewing(
        dir: &std::path::Path,
        scripts: &[&str],
    ) -> (
        FakeCore,
        VisualTestAppContext,
        WindowHandle<FrameView>,
        Entity<FrameView>,
    ) {
        let scripts = scripts
            .iter()
            .map(|s| Script::parse("review", s).unwrap())
            .collect();
        let core = FakeCore::serve(dir, scripts).unwrap();
        let (mut cx, window, frame) = open();
        frame.update(&mut cx, |view, _| {
            view.set_review_socket(core.socket().to_path_buf())
        });
        let ws = Workspace {
            tree: tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
            .unwrap();
        (core, cx, window, frame)
    }

    fn review_state(
        cx: &VisualTestAppContext,
        frame: &Entity<FrameView>,
    ) -> Option<(ReviewState, usize)> {
        frame.read_with(cx, |v, cx| v.review_state(cx))
    }

    /// The review opens over the panes on the focused pane's folder; a watching
    /// core means no polling however long it stays; Esc closes it, tells core
    /// to stop watching (the script's last line) and the frame has the focus.
    pub fn a_watched_review_opens_without_polling_and_esc_closes_it() {
        let dir = tempfile::tempdir().unwrap();
        let (core, mut cx, window, frame) = reviewing(dir.path(), &[REVIEW_OPEN, WATCH_OK, WRITER]);
        assert_eq!(review_state(&cx, &frame), None);
        act(&mut cx, window, "review.open");
        assert_eq!(review_state(&cx, &frame), Some((ReviewState::Ready, 1)));
        // A poll would ask `review.diff` again: the fake core has no answer for it.
        cx.advance_clock(Duration::from_secs(10));
        assert_eq!(review_state(&cx, &frame), Some((ReviewState::Ready, 1)));
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        assert_eq!(review_state(&cx, &frame), None, "Esc closes it");
        let on_frame = window
            .update(&mut cx, |view, window, cx| {
                view.opener_focus(cx).is_focused(window)
            })
            .unwrap();
        assert!(on_frame, "the focus is back on the window");
        assert_eq!(core.finish(), Ok(()));
    }

    /// An older core refuses `review.watch`: the view looks again every 2 s;
    /// the same key closes it.
    pub fn a_review_over_an_older_core_polls_and_the_same_key_closes_it() {
        let dir = tempfile::tempdir().unwrap();
        let both = format!("{REVIEW_OPEN}{REVIEW_POLL}");
        let (core, mut cx, window, frame) = reviewing(dir.path(), &[&both, WATCH_REFUSED, WRITER]);
        act(&mut cx, window, "review.open");
        assert_eq!(review_state(&cx, &frame), Some((ReviewState::Ready, 1)));
        cx.advance_clock(Duration::from_secs(3));
        assert_eq!(review_state(&cx, &frame), Some((ReviewState::Ready, 2)));
        act(&mut cx, window, "review.open");
        assert_eq!(review_state(&cx, &frame), None);
        assert_eq!(core.finish(), Ok(()));
    }

    /// The review's own connection: it only says hello (nothing is written).
    const WRITER: &str = r#"
{"recv": {"id": "@hello", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@hello", "result": {"version": 1}}}
"#;

    /// `review.open` returns before core has been asked anything: the calls go
    /// out on the background executor, so a slow or hung core cannot freeze the
    /// window. The view appears when they are answered.
    pub fn a_review_opens_off_the_ui_thread() {
        let dir = tempfile::tempdir().unwrap();
        let (core, mut cx, window, frame) = reviewing(dir.path(), &[REVIEW_OPEN, WATCH_OK, WRITER]);
        window
            .update(&mut cx, |view, window, cx| {
                view.act("review.open", window, cx)
            })
            .unwrap();
        assert_eq!(
            review_state(&cx, &frame),
            None,
            "nothing is on screen before core answered"
        );
        cx.run_until_parked();
        assert_eq!(review_state(&cx, &frame), Some((ReviewState::Ready, 1)));
        act(&mut cx, window, "review.open");
        assert_eq!(core.finish(), Ok(()));
    }

    /// A probe that starts and never answers: a core that hangs.
    fn silent() -> Guard {
        Guard {
            probe: Some(Box::new(|executor| {
                executor.spawn(std::future::pending::<Option<Running>>())
            })),
            ..Guard::default()
        }
    }

    fn wait_out_the_probe(cx: &mut VisualTestAppContext) {
        cx.advance_clock(Duration::from_secs(PROBE_SECS + 1));
        cx.run_until_parked();
    }

    /// A core that never answers does not block quit: the call returns, the
    /// window still takes updates, and once the time is out the dialog asks.
    pub fn quit_with_a_silent_core_asks_after_the_timeout() {
        let (mut cx, window, frame) = open_with(silent());
        let may = window
            .update(&mut cx, |view, window, cx| view.guard_quit(window, cx))
            .unwrap();
        cx.run_until_parked();
        assert!(!may, "does not quit before core answers");
        assert!(
            !frame.read_with(&cx, |v, _| v.dialog_open()),
            "still probing"
        );
        window.update(&mut cx, |_, _, cx| cx.notify()).unwrap();
        wait_out_the_probe(&mut cx);
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()), "asks anyway");
        let done = window
            .update(&mut cx, |view, window, cx| {
                view.dialog_activate("quit", window, cx)
            })
            .unwrap();
        assert_eq!(done, Done::Quit, "confirming still quits; nothing killed");
    }

    /// The same for the restart to update.
    pub fn restart_with_a_silent_core_asks_after_the_timeout() {
        let (mut cx, window, frame) = open_with(silent());
        window
            .update(&mut cx, |view, window, cx| view.restart(window, cx))
            .unwrap();
        wait_out_the_probe(&mut cx);
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()));
        let done = window
            .update(&mut cx, |view, window, cx| {
                view.dialog_activate("quit", window, cx)
            })
            .unwrap();
        assert_eq!(done, Done::Restart);
    }

    /// Closing a pane never kills on a guess: a silent core leaves it open.
    pub fn closing_a_pane_with_a_silent_core_keeps_it() {
        let stopped: Rc<RefCell<Vec<String>>> = Rc::default();
        let seen = stopped.clone();
        let mut guard = silent();
        guard.stopper = Some(Box::new(move |ids| {
            seen.borrow_mut().extend_from_slice(ids)
        }));
        let (mut cx, window, frame) = open_with(guard);
        let ws = Workspace {
            tree: tree(),
            ..Workspace::default()
        };
        window
            .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
            .unwrap();
        window
            .update(&mut cx, |view, window, cx| {
                view.guard_close("main.p1", window, cx)
            })
            .unwrap();
        wait_out_the_probe(&mut cx);
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
        assert!(stopped.borrow().is_empty());
    }

    /// A second ask while one waits is ignored: one dialog, not two.
    pub fn a_second_quit_while_probing_is_ignored() {
        let (mut cx, window, frame) = open_with(silent());
        for _ in 0..2 {
            window
                .update(&mut cx, |view, window, cx| view.guard_quit(window, cx))
                .unwrap();
        }
        wait_out_the_probe(&mut cx);
        assert!(frame.read_with(&cx, |v, _| v.dialog_open()));
        cx.simulate_keystrokes(window.into(), "escape");
        cx.run_until_parked();
        assert!(!frame.read_with(&cx, |v, _| v.dialog_open()), "one dialog");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    {
        let cases: &[(&str, fn())] = &[
            (
                "the_branches_tab_switches_with_the_keyboard",
                cases::git::the_branches_tab_switches_with_the_keyboard,
            ),
            (
                "a_refused_switch_shows_gits_error_and_changes_nothing",
                cases::git::a_refused_switch_shows_gits_error_and_changes_nothing,
            ),
            (
                "a_commit_goes_through_preview_and_result_and_leaves_unstaged_files_out",
                cases::git::a_commit_goes_through_preview_and_result_and_leaves_unstaged_files_out,
            ),
            (
                "esc_on_the_preview_cancels_the_commit",
                cases::git::esc_on_the_preview_cancels_the_commit,
            ),
            ("no_message_no_preview", cases::git::no_message_no_preview),
            (
                "a_failing_hook_shows_its_output_and_keeps_the_staged_file",
                cases::git::a_failing_hook_shows_its_output_and_keeps_the_staged_file,
            ),
            (
                "s_stages_and_unstages_the_focused_file",
                cases::git::s_stages_and_unstages_the_focused_file,
            ),
            (
                "git_open_shows_the_repository_and_the_same_key_closes_it",
                cases::git::git_open_shows_the_repository_and_the_same_key_closes_it,
            ),
            (
                "git_open_outside_a_repository_shows_gits_message",
                cases::git::git_open_outside_a_repository_shows_gits_message,
            ),
            (
                "an_empty_window_says_what_to_do",
                cases::an_empty_window_says_what_to_do,
            ),
            (
                "tab_new_with_no_space_makes_a_space_first",
                cases::tab_new_with_no_space_makes_a_space_first,
            ),
            (
                "a_space_without_a_tab_gets_a_terminal_in_home",
                cases::a_space_without_a_tab_gets_a_terminal_in_home,
            ),
            (
                "the_sidebar_and_right_panel_toggle_and_persist",
                cases::the_sidebar_and_right_panel_toggle_and_persist,
            ),
            (
                "the_sidebar_comes_back_with_a_second_toggle",
                cases::the_sidebar_comes_back_with_a_second_toggle,
            ),
            (
                "help_opens_with_the_key_and_esc_returns_the_focus",
                cases::help_opens_with_the_key_and_esc_returns_the_focus,
            ),
            (
                "a_fourth_toast_drops_the_oldest",
                cases::a_fourth_toast_drops_the_oldest,
            ),
            (
                "a_toast_goes_after_six_seconds_and_hover_pauses_it",
                cases::a_toast_goes_after_six_seconds_and_hover_pauses_it,
            ),
            (
                "a_toast_never_takes_the_focus",
                cases::a_toast_never_takes_the_focus,
            ),
            (
                "a_toast_action_shows_its_pane",
                cases::a_toast_action_shows_its_pane,
            ),
            (
                "a_blocked_agent_raises_one_notice_and_the_bell_counts_it",
                cases::a_blocked_agent_raises_one_notice_and_the_bell_counts_it,
            ),
            (
                "a_finished_agent_raises_a_notice_once_and_an_exit_clears_a_blocked_one",
                cases::a_finished_agent_raises_a_notice_once_and_an_exit_clears_a_blocked_one,
            ),
            (
                "the_bell_opens_the_menu_and_opening_a_notice_focuses_its_pane",
                cases::the_bell_opens_the_menu_and_opening_a_notice_focuses_its_pane,
            ),
            (
                "the_inbox_open_action_shows_the_menu",
                cases::the_inbox_open_action_shows_the_menu,
            ),
            ("mark_all_leaves_no_badge", cases::mark_all_leaves_no_badge),
            (
                "the_inbox_survives_a_restart",
                cases::the_inbox_survives_a_restart,
            ),
            (
                "a_notice_of_a_gone_terminal_says_so_and_is_read",
                cases::a_notice_of_a_gone_terminal_says_so_and_is_read,
            ),
            (
                "settings_opens_over_the_window_and_esc_returns_the_focus",
                cases::settings_opens_over_the_window_and_esc_returns_the_focus,
            ),
            (
                "a_dialog_request_is_hosted_and_esc_returns_the_focus",
                cases::a_dialog_request_is_hosted_and_esc_returns_the_focus,
            ),
            (
                "command_j_focuses_the_next_decisions_pane",
                cases::command_j_focuses_the_next_decisions_pane,
            ),
            (
                "a_blocked_agent_in_the_roster_feeds_the_queue",
                cases::a_blocked_agent_in_the_roster_feeds_the_queue,
            ),
            (
                "allow_sends_the_key_and_shows_the_receipt",
                cases::allow_sends_the_key_and_shows_the_receipt,
            ),
            (
                "a_refused_answer_leaves_the_card_pending",
                cases::a_refused_answer_leaves_the_card_pending,
            ),
            (
                "the_docked_card_keeps_its_answers_off_and_follows_the_agent",
                cases::the_docked_card_keeps_its_answers_off_and_follows_the_agent,
            ),
            (
                "an_icon_takes_the_color_of_its_parent",
                cases::an_icon_takes_the_color_of_its_parent,
            ),
            (
                "the_queue_hangs_under_the_pill_without_a_scrim",
                cases::the_queue_hangs_under_the_pill_without_a_scrim,
            ),
            (
                "the_queue_lists_oldest_first_and_picks_a_pane",
                cases::the_queue_lists_oldest_first_and_picks_a_pane,
            ),
            (
                "a_closed_pane_reopens_with_the_shortcut",
                cases::a_closed_pane_reopens_with_the_shortcut,
            ),
            (
                "quit_with_a_silent_core_asks_after_the_timeout",
                cases::quit_with_a_silent_core_asks_after_the_timeout,
            ),
            (
                "restart_with_a_silent_core_asks_after_the_timeout",
                cases::restart_with_a_silent_core_asks_after_the_timeout,
            ),
            (
                "closing_a_pane_with_a_silent_core_keeps_it",
                cases::closing_a_pane_with_a_silent_core_keeps_it,
            ),
            (
                "a_second_quit_while_probing_is_ignored",
                cases::a_second_quit_while_probing_is_ignored,
            ),
            (
                "the_notice_goes_after_six_seconds",
                cases::the_notice_goes_after_six_seconds,
            ),
            (
                "a_missing_folder_asks_before_reopening",
                cases::a_missing_folder_asks_before_reopening,
            ),
            (
                "the_card_opens_a_new_one_in_the_workspace_folder",
                cases::the_card_opens_a_new_one_in_the_workspace_folder,
            ),
            (
                "the_update_button_follows_the_machine",
                cases::the_update_button_follows_the_machine,
            ),
            (
                "the_app_section_buttons_step_the_machine",
                cases::the_app_section_buttons_step_the_machine,
            ),
            (
                "without_an_updater_a_check_changes_nothing",
                cases::without_an_updater_a_check_changes_nothing,
            ),
            (
                "a_live_updater_shows_the_pill_and_remembers_a_skip",
                cases::a_live_updater_shows_the_pill_and_remembers_a_skip,
            ),
            (
                "restarting_with_work_running_asks_first",
                cases::restarting_with_work_running_asks_first,
            ),
            (
                "restarting_with_nothing_running_needs_no_dialog",
                cases::restarting_with_nothing_running_needs_no_dialog,
            ),
            (
                "quit_with_nothing_running_needs_no_dialog",
                cases::quit_with_nothing_running_needs_no_dialog,
            ),
            (
                "quit_with_a_working_agent_asks_and_enter_does_not_quit",
                cases::quit_with_a_working_agent_asks_and_enter_does_not_quit,
            ),
            (
                "confirming_quit_quits_without_killing",
                cases::confirming_quit_quits_without_killing,
            ),
            (
                "closing_a_working_pane_asks_and_stop_kills_its_terminal",
                cases::closing_a_working_pane_asks_and_stop_kills_its_terminal,
            ),
            (
                "closing_an_idle_agent_pane_needs_no_dialog",
                cases::closing_an_idle_agent_pane_needs_no_dialog,
            ),
            (
                "the_model_actions_send_their_calls",
                cases::the_model_actions_send_their_calls,
            ),
            (
                "without_the_model_the_actions_send_nothing",
                cases::without_the_model_the_actions_send_nothing,
            ),
            (
                "a_close_with_children_asks_then_retries_with_children",
                cases::a_close_with_children_asks_then_retries_with_children,
            ),
            (
                "a_new_space_gets_its_first_tab",
                cases::a_new_space_gets_its_first_tab,
            ),
            (
                "a_watched_review_opens_without_polling_and_esc_closes_it",
                cases::a_watched_review_opens_without_polling_and_esc_closes_it,
            ),
            (
                "a_review_over_an_older_core_polls_and_the_same_key_closes_it",
                cases::a_review_over_an_older_core_polls_and_the_same_key_closes_it,
            ),
            (
                "a_review_opens_off_the_ui_thread",
                cases::a_review_opens_off_the_ui_thread,
            ),
            (
                "an_unknown_ask_docks_with_the_focus_on_no_permitir",
                cases::asks::an_unknown_ask_docks_with_the_focus_on_no_permitir,
            ),
            (
                "esc_denies_an_ask_and_sends_nothing",
                cases::asks::esc_denies_an_ask_and_sends_nothing,
            ),
            (
                "a_form_answers_what_was_typed_through_ui_answer",
                cases::asks::a_form_answers_what_was_typed_through_ui_answer,
            ),
            (
                "a_newer_revision_says_the_question_changed_and_keeps_the_text",
                cases::asks::a_newer_revision_says_the_question_changed_and_keeps_the_text,
            ),
            (
                "two_asks_show_the_oldest_and_count_both",
                cases::asks::two_asks_show_the_oldest_and_count_both,
            ),
            (
                "save_runs_aval_secrets_set_and_answers_saved_without_a_value",
                cases::asks::save_runs_aval_secrets_set_and_answers_saved_without_a_value,
            ),
            (
                "a_secret_terminal_that_fails_answers_not_saved",
                cases::asks::a_secret_terminal_that_fails_answers_not_saved,
            ),
            (
                "generate_runs_aval_secrets_gen",
                cases::asks::generate_runs_aval_secrets_gen,
            ),
            (
                "a_checklist_is_not_an_ask",
                cases::asks::a_checklist_is_not_an_ask,
            ),
            (
                "a_shown_checklist_is_drawn_and_a_tick_counts",
                cases::checklist::a_shown_checklist_is_drawn_and_a_tick_counts,
            ),
            (
                "sending_answers_the_ticked_ids_and_closes_the_panel",
                cases::checklist::sending_answers_the_ticked_ids_and_closes_the_panel,
            ),
            (
                "a_stale_answer_drops_the_draft_and_says_so",
                cases::checklist::a_stale_answer_drops_the_draft_and_says_so,
            ),
            (
                "skip_hides_the_panel_and_sends_nothing",
                cases::checklist::skip_hides_the_panel_and_sends_nothing,
            ),
            (
                "a_newer_revision_after_skip_shows_again",
                cases::checklist::a_newer_revision_after_skip_shows_again,
            ),
            (
                "a_newer_revision_replaces_the_rows_live",
                cases::checklist::a_newer_revision_replaces_the_rows_live,
            ),
            (
                "header_click_and_arrow_enter_sort",
                cases::table::header_click_and_arrow_enter_sort,
            ),
            (
                "rev_bump_keeps_sort_column",
                cases::table::rev_bump_keeps_sort_column,
            ),
            (
                "cells_are_not_editable",
                cases::table::cells_are_not_editable,
            ),
            (
                "an_empty_table_says_sin_filas",
                cases::table::an_empty_table_says_sin_filas,
            ),
            (
                "closing_hides_it_here_until_a_newer_revision",
                cases::table::closing_hides_it_here_until_a_newer_revision,
            ),
            (
                "a_table_is_not_a_checklist",
                cases::table::a_table_is_not_a_checklist,
            ),
            (
                "ten_thousand_rows_draw_and_sort_without_building_them_all",
                cases::table::ten_thousand_rows_draw_and_sort_without_building_them_all,
            ),
            (
                "a_row_and_the_table_pin_with_their_kinds",
                cases::table::a_row_and_the_table_pin_with_their_kinds,
            ),
            (
                "a_panel_listed_as_answered_says_so",
                cases::checklist::a_panel_listed_as_answered_says_so,
            ),
            (
                "the_plan_opens_on_the_pane_folder_and_follows_the_file",
                cases::plan::the_plan_opens_on_the_pane_folder_and_follows_the_file,
            ),
            (
                "the_tasks_chip_opens_the_plan_of_the_conversations_folder",
                cases::plan::the_tasks_chip_opens_the_plan_of_the_conversations_folder,
            ),
            (
                "the_plan_takes_runs_from_core_with_tests_and_follows_run_changed",
                cases::plan::the_plan_takes_runs_from_core_with_tests_and_follows_run_changed,
            ),
            (
                "a_core_without_runs_ls_gives_the_plan_back_to_the_run_files",
                cases::plan::a_core_without_runs_ls_gives_the_plan_back_to_the_run_files,
            ),
            (
                "a_run_changed_does_not_notify_the_frame",
                cases::plan::a_run_changed_does_not_notify_the_frame,
            ),
            (
                "a_diagram_link_opens_the_panel_beside_the_panes",
                cases::diagram::a_diagram_link_opens_the_panel_beside_the_panes,
            ),
            (
                "an_exited_tab_is_not_listed",
                cases::tabs::an_exited_tab_is_not_listed,
            ),
            (
                "tab_keys_switch_the_tab_shown",
                cases::tabs::tab_keys_switch_the_tab_shown,
            ),
            (
                "space_keys_switch_the_space_shown",
                cases::tabs::space_keys_switch_the_space_shown,
            ),
            (
                "pane_go_moves_the_focus",
                cases::tabs::pane_go_moves_the_focus,
            ),
            (
                "a_tab_of_the_bar_is_shown_when_picked",
                cases::tabs::a_tab_of_the_bar_is_shown_when_picked,
            ),
            (
                "closing_a_tab_from_the_bar_closes_its_panes",
                cases::tabs::closing_a_tab_from_the_bar_closes_its_panes,
            ),
            (
                "a_tab_has_a_close_button_with_a_label",
                cases::tabs::a_tab_has_a_close_button_with_a_label,
            ),
            (
                "renaming_a_tab_sends_the_name_on_enter",
                cases::tabs::renaming_a_tab_sends_the_name_on_enter,
            ),
            (
                "escape_cancels_a_rename",
                cases::tabs::escape_cancels_a_rename,
            ),
            (
                "an_empty_name_is_not_sent",
                cases::tabs::an_empty_name_is_not_sent,
            ),
            (
                "renaming_a_space_sends_workspace_rename",
                cases::tabs::renaming_a_space_sends_workspace_rename,
            ),
            (
                "a_double_click_renames_the_tab_clicked",
                cases::tabs::a_double_click_renames_the_tab_clicked,
            ),
            (
                "a_double_click_on_a_sidebar_row_renames_it",
                cases::tabs::a_double_click_on_a_sidebar_row_renames_it,
            ),
            (
                "closing_an_idle_pane_makes_it_reopenable",
                cases::close::closing_an_idle_pane_makes_it_reopenable,
            ),
            (
                "a_refused_close_leaves_nothing_to_reopen",
                cases::close::a_refused_close_leaves_nothing_to_reopen,
            ),
            (
                "closing_a_tab_with_a_working_agent_asks_first",
                cases::close::closing_a_tab_with_a_working_agent_asks_first,
            ),
            (
                "closing_a_tab_of_idle_panes_needs_no_dialog",
                cases::close::closing_a_tab_of_idle_panes_needs_no_dialog,
            ),
            (
                "a_new_terminal_from_a_missing_folder_opens_in_the_workspace_folder",
                cases::close::a_new_terminal_from_a_missing_folder_opens_in_the_workspace_folder,
            ),
            (
                "a_new_terminal_from_a_folder_that_exists_says_nothing",
                cases::close::a_new_terminal_from_a_folder_that_exists_says_nothing,
            ),
            (
                "an_agent_tab_in_a_missing_folder_shows_the_card",
                cases::close::an_agent_tab_in_a_missing_folder_shows_the_card,
            ),
            (
                "the_card_opens_a_new_tab_in_the_workspace_folder",
                cases::close::the_card_opens_a_new_tab_in_the_workspace_folder,
            ),
            (
                "a_terminal_tab_in_a_missing_folder_shows_no_card",
                cases::close::a_terminal_tab_in_a_missing_folder_shows_no_card,
            ),
            (
                "the_hub_opens_on_its_action_and_esc_closes_it",
                cases::hub::the_hub_opens_on_its_action_and_esc_closes_it,
            ),
            (
                "the_aval_chip_opens_the_hub",
                cases::hub::the_aval_chip_opens_the_hub,
            ),
            (
                "notas_shows_the_notes_by_kind_and_reads_them_again_each_visit",
                cases::hub_notes::notas_shows_the_notes_by_kind_and_reads_them_again_each_visit,
            ),
            (
                "anadir_runs_notes_add_in_the_folder_and_reads_the_notes_again",
                cases::hub_notes::anadir_runs_notes_add_in_the_folder_and_reads_the_notes_again,
            ),
            (
                "a_secret_looking_note_runs_nothing_and_says_why",
                cases::hub_notes::a_secret_looking_note_runs_nothing_and_says_why,
            ),
            (
                "a_refused_note_shows_the_cli_message_and_keeps_the_text",
                cases::hub_notes::a_refused_note_shows_the_cli_message_and_keeps_the_text,
            ),
            (
                "lecciones_lists_the_lessons_and_a_click_opens_one",
                cases::hub_notes::lecciones_lists_the_lessons_and_a_click_opens_one,
            ),
            (
                "a_failed_lessons_read_leaves_the_notes_alone",
                cases::hub_notes::a_failed_lessons_read_leaves_the_notes_alone,
            ),
            (
                "probar_gives_the_cli_a_payload_and_shows_its_verdict",
                cases::hub_notes::probar_gives_the_cli_a_payload_and_shows_its_verdict,
            ),
            (
                "revisar_proposes_only_when_pressed_and_opens_insights_in_the_folder",
                cases::hub_notes::revisar_proposes_only_when_pressed_and_opens_insights_in_the_folder,
            ),
            (
                "revisar_with_nothing_proposed_opens_no_dialog",
                cases::hub_notes::revisar_with_nothing_proposed_opens_no_dialog,
            ),
            (
                "a_failed_notes_read_says_so_and_retry_reads_it_again",
                cases::hub_notes::a_failed_notes_read_says_so_and_retry_reads_it_again,
            ),
            (
                "a_core_without_notes_ls_says_it_needs_a_newer_one",
                cases::hub_notes::a_core_without_notes_ls_says_it_needs_a_newer_one,
            ),
            (
                "copias_reads_the_backups_and_the_sandboxes_each_time_it_opens",
                cases::hub_backups::copias_reads_the_backups_and_the_sandboxes_each_time_it_opens,
            ),
            (
                "a_failed_backups_read_keeps_the_sandboxes_and_retry_reads_it_again",
                cases::hub_backups::a_failed_backups_read_keeps_the_sandboxes_and_retry_reads_it_again,
            ),
            (
                "restaurar_asks_first_with_cancelar_focused_and_enter_cancels",
                cases::hub_backups::restaurar_asks_first_with_cancelar_focused_and_enter_cancels,
            ),
            (
                "restaurar_reads_the_list_again_on_success_and_says_fallo_on_failure",
                cases::hub_backups::restaurar_reads_the_list_again_on_success_and_says_fallo_on_failure,
            ),
            (
                "reiniciar_and_eliminar_ask_first_and_run_in_the_space_folder",
                cases::hub_backups::reiniciar_and_eliminar_ask_first_and_run_in_the_space_folder,
            ),
            (
                "a_sandbox_write_reads_dev_ls_again_only_when_it_worked",
                cases::hub_backups::a_sandbox_write_reads_dev_ls_again_only_when_it_worked,
            ),
            (
                "a_core_without_backups_ls_says_it_needs_a_newer_one",
                cases::hub_backups::a_core_without_backups_ls_says_it_needs_a_newer_one,
            ),
            (
                "decks_reads_the_plans_each_time_it_opens",
                cases::hub_decks::decks_reads_the_plans_each_time_it_opens,
            ),
            (
                "a_failed_read_retries_and_an_old_core_is_told_so",
                cases::hub_decks::a_failed_read_retries_and_an_old_core_is_told_so,
            ),
            (
                "abrir_pdf_opens_the_picked_pdf_and_a_plan_without_one_opens_nothing",
                cases::hub_decks::abrir_pdf_opens_the_picked_pdf_and_a_plan_without_one_opens_nothing,
            ),
            (
                "rehacer_builds_the_deck_in_the_runner_and_reads_again_on_exit_0",
                cases::hub_decks::rehacer_builds_the_deck_in_the_runner_and_reads_again_on_exit_0,
            ),
            (
                "a_failed_build_shows_falló_and_reads_nothing_again",
                cases::hub_decks::a_failed_build_shows_falló_and_reads_nothing_again,
            ),
            (
                "crear_without_a_spec_runs_nothing",
                cases::hub_decks::crear_without_a_spec_runs_nothing,
            ),
            (
                "revisar_runs_deck_check_and_keeps_its_raw_output",
                cases::hub_decks::revisar_runs_deck_check_and_keeps_its_raw_output,
            ),
            (
                "the_tabs_switch_and_keep_their_place_between_plans",
                cases::hub_decks::the_tabs_switch_and_keep_their_place_between_plans,
            ),
            (
                "a_deck_with_a_spec_reads_its_slides_and_a_thumbnail_picks_one",
                cases::hub_decks::a_deck_with_a_spec_reads_its_slides_and_a_thumbnail_picks_one,
            ),
            (
                "an_invalid_spec_keeps_core_message_and_an_old_core_shows_no_preview",
                cases::hub_decks::an_invalid_spec_keeps_core_message_and_an_old_core_shows_no_preview,
            ),
            (
                "revisar_lists_the_problems_and_ir_a_la_n_selects_that_slide",
                cases::hub_decks::revisar_lists_the_problems_and_ir_a_la_n_selects_that_slide,
            ),
            (
                "an_old_core_without_decks_check_keeps_the_runner",
                cases::hub_decks::an_old_core_without_decks_check_keeps_the_runner,
            ),
            (
                "crear_marks_the_steps_as_they_arrive_and_rereads_on_done",
                cases::hub_decks::crear_marks_the_steps_as_they_arrive_and_rereads_on_done,
            ),
            (
                "crear_lists_the_problems_of_a_refused_spec_and_shows_other_errors",
                cases::hub_decks::crear_lists_the_problems_of_a_refused_spec_and_shows_other_errors,
            ),
            (
                "opening_reads_both_lists_and_writes_nothing",
                cases::hub_skills::opening_reads_both_lists_and_writes_nothing,
            ),
            (
                "a_failed_read_retries_and_an_empty_list_is_empty",
                cases::hub_skills::a_failed_read_retries_and_an_empty_list_is_empty,
            ),
            (
                "a_toggle_previews_then_runs_the_cli_after_confirm_and_reads_again",
                cases::hub_skills::a_toggle_previews_then_runs_the_cli_after_confirm_and_reads_again,
            ),
            (
                "a_tool_asks_for_a_restart_a_skill_off_previews_before_turning_on_and_a_connector_is_locked",
                cases::hub_skills::a_tool_asks_for_a_restart_a_skill_off_previews_before_turning_on_and_a_connector_is_locked,
            ),
            (
                "a_failed_write_says_so_and_reads_nothing_again",
                cases::hub_skills::a_failed_write_says_so_and_reads_nothing_again,
            ),
            (
                "comprobar_costes_runs_the_probe_and_updates_the_table",
                cases::hub_skills::comprobar_costes_runs_the_probe_and_updates_the_table,
            ),
            (
                "a_failed_probe_keeps_the_table_and_shows_a_warning",
                cases::hub_skills::a_failed_probe_keeps_the_table_and_shows_a_warning,
            ),
            (
                "a_found_session_can_be_renamed_and_deleted",
                cases::history::a_found_session_can_be_renamed_and_deleted,
            ),
            (
                "resuming_opens_the_session_in_its_folder_once",
                cases::history::resuming_opens_the_session_in_its_folder_once,
            ),
            (
                "a_new_conversation_from_the_picker_sends_the_text",
                cases::history::a_new_conversation_from_the_picker_sends_the_text,
            ),
            (
                "a_conversation_started_here_is_kept_as_it_goes",
                cases::history::a_conversation_started_here_is_kept_as_it_goes,
            ),
            (
                "typing_searches_after_a_pause_and_a_chip_searches_with_its_type",
                cases::hub_memory::typing_searches_after_a_pause_and_a_chip_searches_with_its_type,
            ),
            (
                "a_core_without_a_memory_store_is_not_searched",
                cases::hub_memory::a_core_without_a_memory_store_is_not_searched,
            ),
            (
                "the_store_core_names_is_kept_and_the_page_still_searches",
                cases::hub_memory::the_store_core_names_is_kept_and_the_page_still_searches,
            ),
            (
                "an_unknown_or_failed_status_keeps_todays_behaviour",
                cases::hub_memory::an_unknown_or_failed_status_keeps_todays_behaviour,
            ),
            (
                "a_blank_query_asks_core_nothing",
                cases::hub_memory::a_blank_query_asks_core_nothing,
            ),
            (
                "empty_old_core_and_failed_searches_are_told_apart",
                cases::hub_memory::empty_old_core_and_failed_searches_are_told_apart,
            ),
            (
                "copiar_puts_the_content_of_the_open_result_on_the_clipboard",
                cases::hub_memory::copiar_puts_the_content_of_the_open_result_on_the_clipboard,
            ),
            (
                "the_page_keeps_the_query_and_opens_on_the_memory_page",
                cases::hub_memory::the_page_keeps_the_query_and_opens_on_the_memory_page,
            ),
            (
                "esc_gives_the_focus_back_after_the_hub_closes",
                cases::hub::esc_gives_the_focus_back_after_the_hub_closes,
            ),
            (
                "esc_closes_the_hub_after_a_click_on_the_scrim",
                cases::hub::esc_closes_the_hub_after_a_click_on_the_scrim,
            ),
            (
                "resumen_shows_what_aval_says",
                cases::hub::resumen_shows_what_aval_says,
            ),
            (
                "a_failed_card_says_so_and_retry_reads_it_again",
                cases::hub::a_failed_card_says_so_and_retry_reads_it_again,
            ),
            (
                "esc_closes_the_help_after_a_click_on_the_scrim",
                cases::overlays::esc_closes_the_help_after_a_click_on_the_scrim,
            ),
            (
                "esc_closes_the_palette_after_a_click_on_the_scrim",
                cases::overlays::esc_closes_the_palette_after_a_click_on_the_scrim,
            ),
            (
                "esc_closes_usage_after_a_click_on_the_scrim",
                cases::overlays::esc_closes_usage_after_a_click_on_the_scrim,
            ),
            (
                "esc_closes_settings_after_a_click_on_the_scrim",
                cases::overlays::esc_closes_settings_after_a_click_on_the_scrim,
            ),
            (
                "esc_cancels_the_confirm_after_a_click_on_its_scrim",
                cases::kanban::esc_cancels_the_confirm_after_a_click_on_its_scrim,
            ),
            (
                "esc_cancels_the_commit_card_after_a_click_on_its_scrim",
                cases::git::esc_cancels_the_commit_card_after_a_click_on_its_scrim,
            ),
            (
                "a_click_inside_the_card_keeps_the_focus_of_its_child",
                cases::overlays::a_click_inside_the_card_keeps_the_focus_of_its_child,
            ),
            (
                "a_core_without_hooks_fails_its_card_and_retry_reads_it_again",
                cases::hub::a_core_without_hooks_fails_its_card_and_retry_reads_it_again,
            ),
            (
                "a_core_without_the_methods_says_it_needs_a_newer_one",
                cases::hub::a_core_without_the_methods_says_it_needs_a_newer_one,
            ),
            (
                "a_missing_started_is_ready_with_no_uptime",
                cases::hub::a_missing_started_is_ready_with_no_uptime,
            ),
            (
                "only_the_resumen_entry_opens_a_page",
                cases::hub::only_the_resumen_entry_opens_a_page,
            ),
            (
                "relay_reads_the_status_each_time_it_opens",
                cases::hub_relay::relay_reads_the_status_each_time_it_opens,
            ),
            (
                "a_disabled_relay_still_loads",
                cases::hub_relay::a_disabled_relay_still_loads,
            ),
            (
                "a_failed_relay_read_says_so_and_retry_reads_again",
                cases::hub_relay::a_failed_relay_read_says_so_and_retry_reads_again,
            ),
            (
                "pausing_runs_the_cli_in_the_folder_and_reads_the_status_again",
                cases::hub_relay::pausing_runs_the_cli_in_the_folder_and_reads_the_status_again,
            ),
            (
                "a_failed_write_says_so_and_reads_nothing_again",
                cases::hub_relay::a_failed_write_says_so_and_reads_nothing_again,
            ),
            (
                "enabling_a_disabled_relay_runs_relay_enable",
                cases::hub_relay::enabling_a_disabled_relay_runs_relay_enable,
            ),
            (
                "the_note_switch_writes_the_opposite_and_reads_the_status_again",
                cases::hub_relay::the_note_switch_writes_the_opposite_and_reads_the_status_again,
            ),
            (
                "a_core_without_the_note_is_never_asked_to_write_it",
                cases::hub_relay::a_core_without_the_note_is_never_asked_to_write_it,
            ),
            (
                "a_failed_note_write_says_why_and_reads_nothing_again",
                cases::hub_relay::a_failed_note_write_says_why_and_reads_nothing_again,
            ),
            (
                "a_core_without_relay_status_needs_a_newer_one",
                cases::hub_relay::a_core_without_relay_status_needs_a_newer_one,
            ),
            (
                "reparar_runs_doctor_fix_and_reads_the_doctor_again",
                cases::hub::reparar_runs_doctor_fix_and_reads_the_doctor_again,
            ),
            (
                "a_failed_run_shows_its_output_and_reads_nothing_again",
                cases::hub::a_failed_run_shows_its_output_and_reads_nothing_again,
            ),
            (
                "actualizar_installs_on_the_channel_and_offers_the_way_back",
                cases::hub::actualizar_installs_on_the_channel_and_offers_the_way_back,
            ),
            (
                "preparar_previews_with_a_dry_run_and_writes_with_the_answer",
                cases::hub::preparar_previews_with_a_dry_run_and_writes_with_the_answer,
            ),
            (
                "aplicar_ajustes_runs_sync_and_reads_salud_and_hooks_again",
                cases::hub::aplicar_ajustes_runs_sync_and_reads_salud_and_hooks_again,
            ),
            (
                "pasar_un_env_shows_names_only_and_imports_the_file",
                cases::hub::pasar_un_env_shows_names_only_and_imports_the_file,
            ),
            (
                "lecciones_and_dokploy_run_what_they_were_opened_with",
                cases::hub::lecciones_and_dokploy_run_what_they_were_opened_with,
            ),
            (
                "loosening_a_guard_rule_asks_first_with_cancelar_focused_and_reads_again",
                cases::hub::loosening_a_guard_rule_asks_first_with_cancelar_focused_and_reads_again,
            ),
            (
                "tightening_a_guard_rule_applies_at_once",
                cases::hub::tightening_a_guard_rule_applies_at_once,
            ),
            (
                "a_project_locked_rule_opens_with_the_primary_disabled",
                cases::hub::a_project_locked_rule_opens_with_the_primary_disabled,
            ),
            (
                "a_looser_preset_asks_first_and_a_stricter_one_applies_at_once",
                cases::hub::a_looser_preset_asks_first_and_a_stricter_one_applies_at_once,
            ),
            (
                "a_floor_rule_cannot_be_loosened",
                cases::hub::a_floor_rule_cannot_be_loosened,
            ),
            (
                "a_probed_command_asks_guard_after_a_pause_and_again_when_a_rule_changes",
                cases::hub::a_probed_command_asks_guard_after_a_pause_and_again_when_a_rule_changes,
            ),
            (
                "the_sheet_has_the_keyboard_back_after_a_dialog",
                cases::hub::the_sheet_has_the_keyboard_back_after_a_dialog,
            ),
            (
                "an_old_core_and_a_failed_probe_are_told_apart",
                cases::hub::an_old_core_and_a_failed_probe_are_told_apart,
            ),
            (
                "secretos_lists_names_and_generar_reads_again_after_exit_zero",
                cases::hub::secretos_lists_names_and_generar_reads_again_after_exit_zero,
            ),
            (
                "a_failed_generar_shows_falló_and_reads_nothing_again",
                cases::hub::a_failed_generar_shows_falló_and_reads_nothing_again,
            ),
            (
                "a_dot_env_import_reads_the_secrets_again",
                cases::hub::a_dot_env_import_reads_the_secrets_again,
            ),
            (
                "each_destructive_dialog_focuses_cancelar_and_runs_only_on_confirm",
                cases::hub::each_destructive_dialog_focuses_cancelar_and_runs_only_on_confirm,
            ),
            (
                "a_destructive_dialog_lists_only_what_aval_knows_about_its_target",
                cases::hub::a_destructive_dialog_lists_only_what_aval_knows_about_its_target,
            ),
            (
                "deleting_a_secret_reads_the_names_again",
                cases::hub::deleting_a_secret_reads_the_names_again,
            ),
            (
                "removing_a_copy_asks_first_then_calls_task_rm_and_says_if_the_branch_stayed",
                cases::hub::removing_a_copy_asks_first_then_calls_task_rm_and_says_if_the_branch_stayed,
            ),
            (
                "a_dirty_copy_and_a_copy_with_terminals_are_refused_with_their_own_dialog",
                cases::hub::a_dirty_copy_and_a_copy_with_terminals_are_refused_with_their_own_dialog,
            ),
            (
                "a_copy_with_terminals_takes_to_the_first_one",
                cases::hub::a_copy_with_terminals_takes_to_the_first_one,
            ),
            (
                "the_conversation_opens_talks_and_closing_drops_the_driver",
                cases::conversation::the_conversation_opens_talks_and_closing_drops_the_driver,
            ),
            (
                "opening_a_terminal_from_a_card_hides_the_conversation_and_keeps_the_agent",
                cases::conversation::opening_a_terminal_from_a_card_hides_the_conversation_and_keeps_the_agent,
            ),
            (
                "the_conversation_follows_relay",
                cases::conversation::the_conversation_follows_relay,
            ),
            (
                "the_ring_card_opens_relay_and_follows_what_changed_there",
                cases::conversation::the_ring_card_opens_relay_and_follows_what_changed_there,
            ),
            (
                "a_changed_file_opens_the_review_and_esc_comes_back_to_the_conversation",
                cases::conversation::a_changed_file_opens_the_review_and_esc_comes_back_to_the_conversation,
            ),
            (
                "a_review_that_does_not_open_leaves_the_conversation",
                cases::conversation::a_review_that_does_not_open_leaves_the_conversation,
            ),
            (
                "the_action_again_closes_the_conversation",
                cases::conversation::the_action_again_closes_the_conversation,
            ),
            (
                "picking_another_agent_starts_a_new_conversation_with_it",
                cases::conversation::picking_another_agent_starts_a_new_conversation_with_it,
            ),
            (
                "the_core_link_sets_the_box_offline",
                cases::conversation::the_core_link_sets_the_box_offline,
            ),
            (
                "the_picker_footer_opens_settings",
                cases::conversation::the_picker_footer_opens_settings,
            ),
            (
                "the_board_opens_with_the_issues_of_gh_and_esc_closes_it",
                cases::kanban::the_board_opens_with_the_issues_of_gh_and_esc_closes_it,
            ),
            (
                "a_keyboard_move_asks_first_and_writes_only_after_the_confirm",
                cases::kanban::a_keyboard_move_asks_first_and_writes_only_after_the_confirm,
            ),
            (
                "a_drop_on_a_column_asks_the_same_question",
                cases::kanban::a_drop_on_a_column_asks_the_same_question,
            ),
            (
                "confirming_a_queued_card_in_working_starts_its_agent_through_core",
                cases::kanban::confirming_a_queued_card_in_working_starts_its_agent_through_core,
            ),
            (
                "a_failed_write_puts_the_card_back_and_says_why",
                cases::kanban::a_failed_write_puts_the_card_back_and_says_why,
            ),
            (
                "a_task_card_takes_terminal_and_tests_from_core_runs",
                cases::kanban::a_task_card_takes_terminal_and_tests_from_core_runs,
            ),
            (
                "a_core_without_runs_ls_leaves_the_terminal_to_the_run_files",
                cases::kanban::a_core_without_runs_ls_leaves_the_terminal_to_the_run_files,
            ),
            (
                "the_run_files_are_read_oldest_first_whatever_the_folder_order",
                cases::kanban::the_run_files_are_read_oldest_first_whatever_the_folder_order,
            ),
            (
                "the_reminder_shows_the_card_then_the_toast_at_the_interval",
                cases::water::the_reminder_shows_the_card_then_the_toast_at_the_interval,
            ),
            (
                "a_disabled_reminder_never_shows",
                cases::water::a_disabled_reminder_never_shows,
            ),
            (
                "a_blocked_agent_holds_the_reminder_until_it_resolves",
                cases::water::a_blocked_agent_holds_the_reminder_until_it_resolves,
            ),
            (
                "without_wait_for_agent_a_blocked_agent_does_not_hold_it",
                cases::water::without_wait_for_agent_a_blocked_agent_does_not_hold_it,
            ),
            (
                "closing_the_toast_counts_the_interval_from_the_close",
                cases::water::closing_the_toast_counts_the_interval_from_the_close,
            ),
            (
                "snoozing_rearms_the_full_show_in_fifteen_minutes",
                cases::water::snoozing_rearms_the_full_show_in_fifteen_minutes,
            ),
            (
                "show_now_plays_once_and_keeps_the_schedule",
                cases::water::show_now_plays_once_and_keeps_the_schedule,
            ),
            (
                "quiet_hours_drop_the_reminder_and_advance_one_interval",
                cases::water::quiet_hours_drop_the_reminder_and_advance_one_interval,
            ),
            (
                "reduced_motion_renders_no_drops",
                cases::water::reduced_motion_renders_no_drops,
            ),
            (
                "toggling_sounds_sends_the_get_result_flipped_and_shows_the_set_result",
                cases::sounds::toggling_sounds_sends_the_get_result_flipped_and_shows_the_set_result,
            ),
            (
                "a_core_without_notify_set_leaves_the_switch_disabled",
                cases::sounds::a_core_without_notify_set_leaves_the_switch_disabled,
            ),
            (
                "an_invalid_notify_file_disables_the_switch_and_shows_the_message",
                cases::sounds::an_invalid_notify_file_disables_the_switch_and_shows_the_message,
            ),
            (
                "a_failed_set_keeps_the_value_and_shows_the_message",
                cases::sounds::a_failed_set_keeps_the_value_and_shows_the_message,
            ),
            (
                "a_second_toggle_while_a_set_is_in_flight_is_ignored",
                cases::sounds::a_second_toggle_while_a_set_is_in_flight_is_ignored,
            ),
            (
                "a_notify_changed_event_flips_the_switch_without_reopening",
                cases::sounds::a_notify_changed_event_flips_the_switch_without_reopening,
            ),
            (
                "a_core_without_the_event_gets_no_subscription",
                cases::sounds::a_core_without_the_event_gets_no_subscription,
            ),
            (
                "an_event_during_a_set_does_not_reopen_the_switch",
                cases::sounds::an_event_during_a_set_does_not_reopen_the_switch,
            ),
            (
                "closing_settings_closes_the_event_connection",
                cases::sounds::closing_settings_closes_the_event_connection,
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
        println!("\nhost: {} passed; {failed} failed", cases.len() - failed);
        if failed > 0 {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "macos"))]
    println!("host: skipped, GPUI windows run on macOS only");
}
