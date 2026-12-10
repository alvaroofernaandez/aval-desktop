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
