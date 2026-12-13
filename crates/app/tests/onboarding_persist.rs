use std::fs;

use aval_desktop::features::onboarding::persist::{mark_seen, set_aval_path, set_keys, set_theme};
use aval_desktop::features::settings::store::Store;
use aval_desktop_core::settings::{KeyStyle, Theme};

fn read(path: &std::path::Path) -> aval_desktop_core::settings::Settings {
    Store::open(path).unwrap().settings().clone()
}

#[test]
fn the_theme_is_saved_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("aval/desktop.toml");
    set_theme(&path, Theme::Light).unwrap();
    assert_eq!(read(&path).appearance.theme, Theme::Light);
}

#[test]
fn the_key_style_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.toml");
    set_keys(&path, KeyStyle::Vim).unwrap();
    assert_eq!(read(&path).keys.style, KeyStyle::Vim);
}

#[test]
fn the_chosen_aval_is_saved_as_core_aval_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.toml");
    set_aval_path(&path, std::path::Path::new("/opt/aval/bin/aval")).unwrap();
    assert_eq!(read(&path).core.aval_path, "/opt/aval/bin/aval");
}

#[test]
fn seen_true_after_skip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.toml");
    assert!(!read(&path).onboarding.seen);
    mark_seen(&path).unwrap();
    assert!(read(&path).onboarding.seen);
}

#[test]
fn other_settings_survive_a_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.toml");
    fs::write(&path, "[terminal]\nfont_size = 15\n").unwrap();
    mark_seen(&path).unwrap();
    assert_eq!(read(&path).terminal.font_size.get(), 15);
}

#[test]
fn an_invalid_file_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.toml");
    fs::write(&path, "this is not toml = = =").unwrap();
    assert!(mark_seen(&path).unwrap().is_none());
    assert_eq!(fs::read_to_string(&path).unwrap(), "this is not toml = = =");
}
