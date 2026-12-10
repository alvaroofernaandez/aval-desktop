use std::fs;
use std::path::PathBuf;

use aval_desktop::logging::{filter, log_path, rotate};
use tracing::level_filters::LevelFilter;

#[test]
fn the_log_sits_in_the_desktop_state_dir() {
    let home = |k: &str| (k == "HOME").then(|| "/h".to_string());
    assert_eq!(
        log_path(home),
        Some(PathBuf::from("/h/.local/state/aval/desktop/desktop.log"))
    );
}

#[test]
fn the_previous_log_becomes_desktop_log_1() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("desktop.log");
    rotate(&log).unwrap();
    fs::write(dir.path().join("desktop.log.1"), "oldest").unwrap();
    fs::write(&log, "previous run").unwrap();
    rotate(&log).unwrap();
    assert!(!log.exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("desktop.log.1")).unwrap(),
        "previous run"
    );
}

#[test]
fn the_level_defaults_to_info() {
    let (f, warning) = filter(None);
    assert_eq!(f.max_level_hint(), Some(LevelFilter::INFO));
    assert_eq!(warning, None);
}

#[test]
fn a_valid_value_sets_the_level() {
    let (f, warning) = filter(Some("debug"));
    assert_eq!(f.max_level_hint(), Some(LevelFilter::DEBUG));
    assert_eq!(warning, None);
}

#[test]
fn an_invalid_value_falls_back_to_info_with_a_warning() {
    let (f, warning) = filter(Some("bogus["));
    assert_eq!(f.max_level_hint(), Some(LevelFilter::INFO));
    assert!(warning.unwrap().contains("bogus["));
}
