//! The Sonidos switch of Settings > Avisos reads and writes through core's
//! `notify.get` and `notify.set` (#224).

use super::*;
use aval_desktop::features::settings::dialog::SettingsDialog;
use aval_desktop::features::settings::sounds::Sounds;
use aval_desktop_protocol::notify::{NotifySettings, Sound};

const BOTH: &str = r#"{"recv": {"id": "@h", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@h", "result": {"version": 1, "methods": ["hello", "notify.get", "notify.set"]}}}
"#;
const NO_SET: &str = r#"{"recv": {"id": "@h", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@h", "result": {"version": 1, "methods": ["hello", "notify.get"]}}}
"#;
const GET: &str = r#"{"recv": {"id": "@g", "method": "notify.get", "params": {}}}
{"send": {"id": "@g", "result": {"sound": {"enabled": false, "blocked": "Ping", "done": "Glass"}, "dnd": {"start": "22:00", "end": "07:30"}, "path": "/c/aval/notify.toml"}}}
"#;
const BAD_GET: &str = r#"{"recv": {"id": "@g", "method": "notify.get", "params": {}}}
{"send": {"id": "@g", "error": {"code": "bad_request", "message": "notify.toml: sound.blocked must be a string"}}}
"#;
// The params equal the get result with only sound.enabled flipped.
const SET: &str = r#"{"recv": {"id": "@s", "method": "notify.set", "params": {"sound": {"enabled": true, "blocked": "Ping", "done": "Glass"}, "dnd": {"start": "22:00", "end": "07:30"}}}}
{"send": {"id": "@s", "result": {"sound": {"enabled": true, "blocked": "Ping", "done": "Glass"}, "dnd": {"start": "22:00", "end": "07:30"}, "path": "/c/aval/notify.toml"}}}
"#;
const BAD_SET: &str = r#"{"recv": {"id": "@s", "method": "notify.set", "params": {}}}
{"send": {"id": "@s", "error": {"code": "internal", "message": "notify.toml: permission denied"}}}
"#;

fn script(parts: &[&str]) -> Script {
    Script::parse("sounds", &parts.concat()).unwrap()
}

/// Settings open over a core playing `scripts`, one per connection.
fn open_settings(
    dir: &std::path::Path,
    scripts: Vec<Script>,
) -> (
    FakeCore,
    VisualTestAppContext,
    Entity<FrameView>,
    Entity<SettingsDialog>,
) {
    let (core, cx, _, frame, dialog) = open_settings_in(dir, scripts);
    (core, cx, frame, dialog)
}

/// As `open_settings`, with the window the dialog is shown in.
fn open_settings_in(
    dir: &std::path::Path,
    scripts: Vec<Script>,
) -> (
    FakeCore,
    VisualTestAppContext,
    gpui::AnyWindowHandle,
    Entity<FrameView>,
    Entity<SettingsDialog>,
) {
    let core = FakeCore::serve(dir, scripts).unwrap();
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_review_socket(core.socket().to_path_buf())
    });
    act(&mut cx, window, "layout.toggle_right");
    act(&mut cx, window, "app.settings");
    let dialog = frame.read_with(&cx, |v, _| v.settings_dialog()).unwrap();
    (core, cx, window.into(), frame, dialog)
}

/// Waits for the background call to land in the dialog.
fn settle(
    cx: &mut VisualTestAppContext,
    dialog: &Entity<SettingsDialog>,
    done: fn(&Sounds) -> bool,
) {
    for _ in 0..100 {
        cx.run_until_parked();
        if dialog.read_with(cx, |d, _| done(d.sounds())) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn shown(cx: &VisualTestAppContext, dialog: &Entity<SettingsDialog>) -> Sounds {
    dialog.read_with(cx, |d, _| d.sounds().clone())
}

/// Toggling sends one `notify.set` with the last `notify.get` result, only
/// `sound.enabled` flipped; the switch and the agents footer show the result.
pub fn toggling_sounds_sends_the_get_result_flipped_and_shows_the_set_result() {
    let dir = tempfile::tempdir().unwrap();
    let (core, mut cx, frame, dialog) =
        open_settings(dir.path(), vec![script(&[BOTH, GET]), script(&[BOTH, SET])]);
    settle(&mut cx, &dialog, |s| s.enabled);
    let on = |on, enabled| Sounds {
        on,
        enabled,
        note: None,
    };
    assert_eq!(shown(&cx, &dialog), on(false, true));
    dialog.update(&mut cx, |d, cx| d.toggle_sounds(cx));
    settle(&mut cx, &dialog, |s| s.on);
    assert_eq!(shown(&cx, &dialog), on(true, true));
    assert_eq!(frame.read_with(&cx, |v, _| v.footer_sounds()), Some(true));
    assert_eq!(
        core.finish(),
        Ok(()),
        "one get, then one set with the flipped object"
    );
}

/// A core without `notify.set` leaves the switch disabled and gets no notify call.
pub fn a_core_without_notify_set_leaves_the_switch_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let (core, mut cx, _, dialog) = open_settings(dir.path(), vec![script(&[NO_SET])]);
    // Core played its hello; the dialog has applied the answer when it counts a read.
    for _ in 0..100 {
        cx.run_until_parked();
        if dialog.read_with(&cx, |d, _| d.sounds_reads()) == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(dialog.read_with(&cx, |d, _| d.sounds_reads()), 1);
    assert_eq!(shown(&cx, &dialog), Sounds::default());
    dialog.update(&mut cx, |d, cx| d.toggle_sounds(cx));
    cx.run_until_parked();
    assert_eq!(shown(&cx, &dialog), Sounds::default());
    assert_eq!(
        core.finish(),
        Ok(()),
        "only the hello was played, no notify call"
    );
}

/// An invalid notify.toml disables the switch and the row shows core's message.
pub fn an_invalid_notify_file_disables_the_switch_and_shows_the_message() {
    let dir = tempfile::tempdir().unwrap();
    let (core, mut cx, _, dialog) = open_settings(dir.path(), vec![script(&[BOTH, BAD_GET])]);
    settle(&mut cx, &dialog, |s| s.note.is_some());
    let got = shown(&cx, &dialog);
    assert!(!got.enabled);
    assert_eq!(
        got.note.as_deref(),
        Some("notify.toml: sound.blocked must be a string")
    );
    assert_eq!(core.finish(), Ok(()));
}

/// A failed set keeps the previous value and the row shows core's message.
pub fn a_failed_set_keeps_the_value_and_shows_the_message() {
    let dir = tempfile::tempdir().unwrap();
    let (core, mut cx, frame, dialog) = open_settings(
        dir.path(),
        vec![script(&[BOTH, GET]), script(&[BOTH, BAD_SET])],
    );
    settle(&mut cx, &dialog, |s| s.enabled);
    let before = frame.read_with(&cx, |v, _| v.footer_sounds());
    dialog.update(&mut cx, |d, cx| d.toggle_sounds(cx));
    settle(&mut cx, &dialog, |s| s.note.is_some());
    let got = shown(&cx, &dialog);
    assert!(!got.on && got.enabled, "the switch keeps its value");
    assert_eq!(got.note.as_deref(), Some("notify.toml: permission denied"));
    assert_eq!(frame.read_with(&cx, |v, _| v.footer_sounds()), before);
    assert_eq!(core.finish(), Ok(()));
}

/// A second click while a `notify.set` is in flight is ignored: one set only.
pub fn a_second_toggle_while_a_set_is_in_flight_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let (core, mut cx, _, dialog) =
        open_settings(dir.path(), vec![script(&[BOTH, GET]), script(&[BOTH, SET])]);
    settle(&mut cx, &dialog, |s| s.enabled);
    dialog.update(&mut cx, |d, cx| {
        d.toggle_sounds(cx);
        d.toggle_sounds(cx);
    });
    settle(&mut cx, &dialog, |s| s.on || s.note.is_some());
    assert_eq!(
        shown(&cx, &dialog),
        Sounds {
            on: true,
            enabled: true,
            note: None
        }
    );
    assert_eq!(core.finish(), Ok(()), "one get and one set");
}

const EVENTS: &str = r#"{"recv": {"id": "@h", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@h", "result": {"version": 1, "methods": ["hello", "notify.get", "notify.set"], "events": ["notify.changed"]}}}
{"recv": {"id": "@sub", "method": "subscribe", "params": {"terminals": ["-"]}}}
{"send": {"id": "@sub", "result": {}}}
"#;
const CHANGED_ON: &str = r#"{"send": {"event": "notify.changed", "notify": {"sound": {"enabled": true, "blocked": "Ping", "done": "Glass"}, "dnd": null, "path": "/c/aval/notify.toml"}}}
"#;

/// A `notify.changed` while Settings is open flips the switch with no reopen.
pub fn a_notify_changed_event_flips_the_switch_without_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let (core, mut cx, frame, dialog) =
        open_settings(dir.path(), vec![script(&[EVENTS, GET, CHANGED_ON])]);
    settle(&mut cx, &dialog, |s| s.on);
    assert_eq!(
        shown(&cx, &dialog),
        Sounds {
            on: true,
            enabled: true,
            note: None
        }
    );
    assert_eq!(frame.read_with(&cx, |v, _| v.footer_sounds()), Some(true));
    assert_eq!(core.finish(), Ok(()), "hello, subscribe, get");
}

/// A core whose `hello.events` lacks `notify.changed` is never asked to subscribe.
pub fn a_core_without_the_event_gets_no_subscription() {
    let dir = tempfile::tempdir().unwrap();
    let (core, mut cx, _, dialog) = open_settings(dir.path(), vec![script(&[BOTH, GET])]);
    settle(&mut cx, &dialog, |s| s.enabled);
    assert!(shown(&cx, &dialog).enabled);
    assert_eq!(core.finish(), Ok(()), "hello and get only");
}

/// An event during a set shows core's value, but the switch takes no second
/// toggle until the set returns: one set only.
pub fn an_event_during_a_set_does_not_reopen_the_switch() {
    let dir = tempfile::tempdir().unwrap();
    let (core, mut cx, _, dialog) =
        open_settings(dir.path(), vec![script(&[BOTH, GET]), script(&[BOTH, SET])]);
    settle(&mut cx, &dialog, |s| s.enabled);
    let event = NotifySettings {
        sound: Sound {
            enabled: true,
            blocked: "Ping".into(),
            done: "Glass".into(),
        },
        ..NotifySettings::default()
    };
    dialog.update(&mut cx, |d, cx| {
        d.toggle_sounds(cx);
        d.notify_changed(event, cx);
        assert!(d.sounds().on, "the event shows core's value at once");
        d.toggle_sounds(cx);
    });
    settle(&mut cx, &dialog, |s| s.on && s.note.is_none());
    assert_eq!(core.finish(), Ok(()), "one get and one set");
}

/// The event connection must not outlive the dialog: core sees it close.
pub fn closing_settings_closes_the_event_connection() {
    let dir = tempfile::tempdir().unwrap();
    // Core waits for a line that only a live connection could send.
    let wait = r#"{"recv": {"id": "@never", "method": "never"}}
"#;
    let (core, mut cx, window, _, dialog) =
        open_settings_in(dir.path(), vec![script(&[EVENTS, GET, wait])]);
    settle(&mut cx, &dialog, |s| s.enabled);
    cx.simulate_keystrokes(window, "escape");
    drop(dialog);
    cx.run_until_parked();
    // The window keeps the views of its last two frames: draw twice to let go of the dialog.
    for _ in 0..2 {
        cx.update_window(window, |_, w, _| w.refresh()).unwrap();
        cx.run_until_parked();
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(core.finish()).unwrap());
    for _ in 0..100 {
        cx.run_until_parked();
        if let Ok(done) = rx.recv_timeout(Duration::from_millis(30)) {
            let why = done.expect_err("core was left waiting");
            assert!(why.contains("connection closed"), "{why}");
            return;
        }
    }
    panic!("the connection stayed open after Settings closed");
}
