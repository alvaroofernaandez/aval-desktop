use std::time::{Duration, Instant};

use aval_desktop_core::settings::{Debounce, State, Window};

const STATE: &str = r#"{
  "window": {"x": 10, "y": 20, "width": 1280, "height": 800, "maximized": false},
  "splits": {"tab-1": [0.5, 0.25]},
  "last_space": "space-2"
}"#;

#[test]
fn a_missing_or_invalid_state_gives_the_defaults() {
    assert_eq!(State::from_json(None), State::default());
    assert_eq!(State::from_json(Some("{not json")), State::default());
    assert_eq!(State::from_json(Some("[1, 2]")), State::default());
}

#[test]
fn the_update_memory_round_trips_and_defaults_to_none() {
    let old = State::from_json(Some(STATE));
    assert_eq!(old.skipped_version, None);
    assert_eq!(old.last_check, None);
    let state = State::from_json(Some(
        r#"{"skipped_version": "0.6.0", "last_check": 1700000000}"#,
    ));
    assert_eq!(state.skipped_version.as_deref(), Some("0.6.0"));
    assert_eq!(state.last_check, Some(1_700_000_000));
    assert_eq!(State::from_json(Some(&state.to_json())), state);
}

#[test]
fn a_state_round_trips() {
    let state = State::from_json(Some(STATE));
    assert_eq!(
        state.window,
        Some(Window {
            x: 10,
            y: 20,
            width: 1280,
            height: 800,
            maximized: false
        })
    );
    assert_eq!(state.splits["tab-1"], [0.5, 0.25]);
    assert_eq!(state.last_space.as_deref(), Some("space-2"));
    assert_eq!(State::from_json(Some(&state.to_json())), state);
}

#[test]
fn implausible_values_fall_back_to_defaults_and_keep_the_rest() {
    let text = r#"{
      "window": {"x": 0, "y": 0, "width": 0, "height": 800, "maximized": false},
      "splits": {"tab-1": [0.5], "tab-2": [1.5], "tab-3": [0.0]},
      "last_space": "space-2"
    }"#;
    let state = State::from_json(Some(text));
    assert_eq!(state.window, None);
    assert_eq!(state.splits.len(), 1);
    assert_eq!(state.splits["tab-1"], [0.5]);
    assert_eq!(state.last_space.as_deref(), Some("space-2"));
}

#[test]
fn a_change_saves_once_2_s_later_and_later_changes_do_not_push_it_back() {
    let t0 = Instant::now();
    let s = Duration::from_secs;
    let mut d = Debounce::default();
    assert!(!d.due(t0));
    d.changed(t0);
    assert!(!d.due(t0 + Duration::from_millis(1999)));
    d.changed(t0 + Duration::from_millis(1500));
    assert_eq!(d.deadline(), Some(t0 + s(2)));
    assert!(d.due(t0 + s(2)));
    assert!(!d.due(t0 + s(3)));
    d.changed(t0 + s(5));
    assert_eq!(d.deadline(), Some(t0 + s(7)));
}

#[test]
fn the_inbox_round_trips_in_state_and_an_old_file_has_none() {
    use aval_desktop_core::inbox::{Inbox, Kind};
    assert!(State::from_json(Some(STATE)).inbox.is_empty());
    let mut inbox = Inbox::default();
    inbox.raise("t1", Kind::Blocked, "aval", None, 10);
    inbox.raise("t2", Kind::Done, "aval", Some("listo".into()), 20);
    let state = State {
        last_space: Some("space-2".into()),
        inbox,
        ..State::default()
    };
    let back = State::from_json(Some(&state.to_json()));
    assert_eq!(back, state);
    assert_eq!(back.inbox.unread(), 2);
}

#[test]
fn the_latest_version_seen_is_kept() {
    assert_eq!(State::from_json(None).latest_version, None);
    let state = State::from_json(Some(r#"{"latest_version": "0.6.0"}"#));
    assert_eq!(state.latest_version.as_deref(), Some("0.6.0"));
    let back = State::from_json(Some(&state.to_json()));
    assert_eq!(back.latest_version.as_deref(), Some("0.6.0"));
}
