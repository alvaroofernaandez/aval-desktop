use std::fs;
use std::path::PathBuf;

use aval_desktop::features::settings::store::{Store, config_path};
use aval_desktop_core::settings::{FontSize, Settings};

#[test]
fn the_config_path_follows_xdg_then_home() {
    let xdg = |k: &str| match k {
        "XDG_CONFIG_HOME" => Some("/x".to_string()),
        "HOME" => Some("/h".to_string()),
        _ => None,
    };
    assert_eq!(
        config_path(xdg),
        Some(PathBuf::from("/x/aval/desktop.toml"))
    );
    let relative = |k: &str| match k {
        "XDG_CONFIG_HOME" => Some("rel".to_string()),
        "HOME" => Some("/h".to_string()),
        _ => None,
    };
    assert_eq!(
        config_path(relative),
        Some(PathBuf::from("/h/.config/aval/desktop.toml"))
    );
    assert_eq!(config_path(|_| None), None);
}

#[test]
fn a_missing_file_writes_nothing_until_a_setting_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("aval/desktop.toml");
    let mut store = Store::open(&path).unwrap();
    assert_eq!(store.settings(), &Settings::default());
    assert!(!path.exists());

    let mut changed = Settings::default();
    changed.terminal.font_size = FontSize::new(15).unwrap();
    assert!(store.save(changed.clone()).unwrap());
    assert_eq!(Store::open(&path).unwrap().settings(), &changed);
    assert_eq!(store.settings(), &changed);
}

#[test]
fn an_invalid_file_is_reported_and_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.toml");
    fs::write(&path, "[terminal]\nfont_size = 99\n").unwrap();
    let mut store = Store::open(&path).unwrap();
    assert!(store.invalid().is_some());
    assert_eq!(store.settings(), &Settings::default());
    assert!(!store.save(Settings::default()).unwrap());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "[terminal]\nfont_size = 99\n"
    );
}

#[test]
fn a_save_keeps_unknown_keys_and_leaves_no_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.toml");
    fs::write(&path, "[extra]\nx = \"y\"\n").unwrap();
    let mut store = Store::open(&path).unwrap();
    assert!(store.save(Settings::default()).unwrap());
    assert!(fs::read_to_string(&path).unwrap().contains("x = \"y\""));
    let names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["desktop.toml"]);
}

#[test]
fn state_json_reads_defaults_when_missing_and_round_trips_atomically() {
    use aval_desktop::features::settings::store::{load_state, save_state, state_path};
    use aval_desktop_core::settings::State;

    let home = |k: &str| (k == "HOME").then(|| "/h".to_string());
    assert_eq!(
        state_path(home),
        Some(PathBuf::from("/h/.local/state/aval/desktop/state.json"))
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop/state.json");
    assert_eq!(load_state(&path), State::default());
    let state = State {
        last_space: Some("space-1".into()),
        ..State::default()
    };
    save_state(&path, &state).unwrap();
    assert_eq!(load_state(&path), state);
    let names: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["state.json"]);
}

#[test]
fn the_inbox_is_written_atomically_and_keeps_the_rest_of_state() {
    use aval_desktop::features::settings::store::{load_state, save_inbox, save_state};
    use aval_desktop_core::inbox::{Inbox, Kind};
    use aval_desktop_core::settings::State;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop/state.json");
    let state = State {
        last_space: Some("space-1".into()),
        ..State::default()
    };
    save_state(&path, &state).unwrap();
    let mut inbox = Inbox::default();
    inbox.raise("t1", Kind::Done, "aval", None, 5);
    save_inbox(&path, &inbox).unwrap();
    let back = load_state(&path);
    assert_eq!(back.last_space.as_deref(), Some("space-1"));
    assert_eq!(back.inbox.unread(), 1);
    let names: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["state.json"]);
}

#[test]
fn a_zoom_writes_only_the_font_size_and_never_over_an_invalid_file() {
    use aval_desktop::features::settings::store::save_font_size;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("aval/desktop.toml");
    // No file yet: the size is written, the rest stays default.
    assert!(save_font_size(&path, FontSize::new(16).unwrap()).unwrap());
    let store = Store::open(&path).unwrap();
    let mut want = Settings::default();
    want.terminal.font_size = FontSize::new(16).unwrap();
    assert_eq!(store.settings(), &want);

    // Another setting and an unknown key survive.
    fs::write(&path, "[extra]\nx = \"y\"\n[motion]\nfades = false\n").unwrap();
    assert!(save_font_size(&path, FontSize::new(11).unwrap()).unwrap());
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("x = \"y\"") && text.contains("fades = false"));
    assert_eq!(
        Store::open(&path)
            .unwrap()
            .settings()
            .terminal
            .font_size
            .get(),
        11
    );

    fs::write(&path, "[terminal]\nfont_size = 99\n").unwrap();
    assert!(!save_font_size(&path, FontSize::new(12).unwrap()).unwrap());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "[terminal]\nfont_size = 99\n"
    );
}
