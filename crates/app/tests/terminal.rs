use aval_desktop::features::terminal::keys::encode;
use aval_desktop::features::terminal::pane::Pane;
use aval_desktop::features::terminal::screen::Size;
use aval_desktop_protocol::events::Event;
use gpui::{Keystroke, Modifiers};

fn pane() -> Pane {
    Pane::new("t1", Size { cols: 20, rows: 4 })
}

fn output(seq: u64, data: &[u8]) -> Event {
    Event::TerminalOutput {
        terminal: "t1".into(),
        data: data.to_vec(),
        seq,
    }
}

fn exited(pane_id: &str, code: Option<i32>) -> Event {
    let code = code.map_or(String::new(), |c| format!(r#","code":{c}"#));
    let json = format!(r#"{{"op":"state","pane":"{pane_id}","state":"exited"{code}}}"#);
    Event::ModelChanged {
        change: Box::new(serde_json::from_str(&json).unwrap()),
    }
}

fn ks(key: &str, key_char: Option<&str>, modifiers: Modifiers) -> Keystroke {
    Keystroke {
        modifiers,
        key: key.into(),
        key_char: key_char.map(Into::into),
    }
}

fn plain(key: &str) -> Keystroke {
    ks(key, None, Modifiers::default())
}

#[test]
fn keys_encode_for_the_shell() {
    let ctrl = Modifiers {
        control: true,
        ..Default::default()
    };
    let alt = Modifiers {
        alt: true,
        ..Default::default()
    };
    let cmd = Modifiers {
        platform: true,
        ..Default::default()
    };
    let text = |key: &str, ch: &str| ks(key, Some(ch), Modifiers::default());
    let cases: Vec<(Keystroke, bool, Option<&[u8]>)> = vec![
        (text("a", "a"), false, Some(b"a")),
        (text("n", "ñ"), false, Some("ñ".as_bytes())),
        (plain("enter"), false, Some(b"\r")),
        (plain("backspace"), false, Some(&[0x7f])),
        (plain("escape"), false, Some(&[0x1b])),
        (plain("tab"), false, Some(b"\t")),
        (plain("up"), false, Some(b"\x1b[A")),
        (plain("up"), true, Some(b"\x1bOA")),
        (plain("left"), false, Some(b"\x1b[D")),
        (plain("delete"), false, Some(b"\x1b[3~")),
        (ks("c", None, ctrl), false, Some(&[3])),
        (ks("d", None, ctrl), false, Some(&[4])),
        (ks("b", None, alt), false, Some(b"\x1bb")),
        (ks("v", Some("v"), cmd), false, None),
    ];
    for (key, app_cursor, want) in cases {
        assert_eq!(encode(&key, app_cursor).as_deref(), want, "{key:?}");
    }
}

/// Replay starts at an arbitrary byte: the lead-in is dropped, the rest shows.
#[test]
fn a_replay_cut_mid_escape_starts_clean() {
    let mut pane = pane();
    assert!(pane.on(&output(4096, b"1;31mjunk\r\nhello")));
    assert_eq!(pane.screen.row_text(0), "hello");
}

#[test]
fn output_seen_twice_is_fed_once() {
    let mut pane = pane();
    assert!(pane.on(&output(0, b"ab")));
    assert!(pane.on(&output(1, b"bcd")), "the unseen tail feeds");
    assert!(!pane.on(&output(0, b"abc")), "all seen: no repaint");
    assert_eq!(pane.screen.row_text(0), "abcd");
}

#[test]
fn resync_and_gap_reset_the_screen() {
    for reset in [
        Event::TerminalResync {
            terminal: "t1".into(),
            seq: 0,
        },
        Event::TerminalGap {
            terminal: "t1".into(),
            dropped: 9,
        },
    ] {
        let mut pane = pane();
        pane.on(&output(0, b"old"));
        pane.on(&reset);
        pane.on(&output(0, b"new"));
        assert_eq!(pane.screen.row_text(0), "new", "{reset:?}");
    }
}

#[test]
fn a_seq_gap_resets_the_screen() {
    let mut pane = pane();
    pane.on(&output(0, b"old\r\n"));
    pane.on(&output(100, b"x\r\nnew"));
    assert_eq!(pane.screen.row_text(0), "new");
}

#[test]
fn other_terminals_do_not_touch_the_screen() {
    let mut pane = pane();
    let other = Event::TerminalOutput {
        terminal: "t2".into(),
        data: b"zzz".to_vec(),
        seq: 0,
    };
    assert!(!pane.on(&other));
    assert_eq!(pane.screen.row_text(0), "");
}

#[test]
fn an_exited_terminal_ends_with_terminado_and_its_code() {
    let mut pane = pane();
    pane.on(&output(0, b"bye"));
    assert_eq!(pane.exit_line(), None);
    assert!(!pane.on(&exited("t2.pane", Some(1))), "another pane");
    assert_eq!(pane.exit_line(), None);
    assert!(pane.on(&exited("t1.pane", Some(137))));
    assert_eq!(pane.exit_line().as_deref(), Some("Terminado (código 137)"));
    assert_eq!(pane.screen.row_text(0), "bye", "the output stays");
}

#[test]
fn an_exit_without_a_code_says_terminado_alone() {
    let mut pane = pane();
    pane.on(&exited("t1.pane", None));
    assert_eq!(pane.exit_line().as_deref(), Some("Terminado"));
}

mod wired {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use aval_desktop::features::terminal::screen::Size;
    use aval_desktop::features::terminal::wire::{coalesce, open};
    use aval_desktop_protocol::fake::{FakeCore, Script};

    const HELLO: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
"#;

    const SUBSCRIBE: &str = r#"
{"recv": {"id": "@sub", "method": "subscribe", "params": {"terminals": ["t1"], "replay": true}}}
{"send": {"id": "@sub", "result": {}}}
"#;

    const SIZE: Size = Size { cols: 20, rows: 4 };

    fn serve(dir: &std::path::Path, requests: &str, events: &str) -> FakeCore {
        let script = |name, body: &str| Script::parse(name, body).unwrap();
        FakeCore::serve(
            dir,
            // The fake plays one connection at a time, in accept order: `open`
            // subscribes first, and the script ends by closing the stream.
            vec![
                script("events", &format!("{HELLO}{SUBSCRIBE}{events}")),
                script("requests", &format!("{HELLO}{requests}")),
            ],
        )
        .unwrap()
    }

    #[test]
    fn typing_reaches_send_as_base64() {
        let dir = tempfile::tempdir().unwrap();
        let send = r#"
{"recv": {"id": "@send", "method": "send", "params": {"id": "t1", "data": "bHMN"}}}
{"send": {"id": "@send", "result": {}}}
"#;
        let core = serve(dir.path(), send, "");
        let mut wired = open(core.socket(), "t1", SIZE, || {}).unwrap();
        wired.send(b"ls\r".to_vec());
        core.finish().unwrap();
        wired.join();
    }

    #[test]
    fn queued_input_goes_out_as_one_chunk() {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(b"b".to_vec()).unwrap();
        tx.send(b"c".to_vec()).unwrap();
        assert_eq!(coalesce(b"a".to_vec(), &rx), b"abc");
    }

    #[test]
    fn a_flood_wakes_the_view_once_per_frame() {
        let flood: String = (0..500)
            .map(|i| {
                format!(
                    r#"{{"send": {{"event": "terminal.output", "terminal": "t1", "data": "YQ0K", "seq": {}}}}}{}"#,
                    i * 3,
                    "\n"
                )
            })
            .collect();
        let dir = tempfile::tempdir().unwrap();
        let core = serve(dir.path(), "", &flood);
        let woke = Arc::new(AtomicUsize::new(0));
        let counter = woke.clone();
        let mut wired = open(core.socket(), "t1", SIZE, move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        core.finish().unwrap();
        wired.join();
        assert_eq!(woke.load(Ordering::SeqCst), 1, "one wake for 500 events");
        assert!(wired.take_dirty());
        assert!(!wired.take_dirty(), "taken once");
        assert_eq!(wired.pane.lock().unwrap().screen.row_text(0), "a");
    }
}
