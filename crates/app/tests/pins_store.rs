use aval_desktop::features::panels::store::{Held, pins_path};
use aval_desktop_core::panels::{Pin, PinKind};

fn tmp() -> std::path::PathBuf {
    tempfile::tempdir()
        .unwrap()
        .keep()
        .join("aval/desktop/pins.json")
}

#[test]
fn the_pins_file_lives_under_the_state_dir() {
    let var = |k: &str| match k {
        "XDG_STATE_HOME" => Some("/s".to_string()),
        "HOME" => Some("/h".to_string()),
        _ => None,
    };
    assert_eq!(
        pins_path(var).unwrap().to_str(),
        Some("/s/aval/desktop/pins.json")
    );
    let home = |k: &str| (k == "HOME").then(|| "/h".to_string());
    assert_eq!(
        pins_path(home).unwrap().to_str(),
        Some("/h/.local/state/aval/desktop/pins.json")
    );
    assert!(pins_path(|_| None).is_none());
}

#[test]
fn a_pin_survives_a_restart_and_stays_in_its_repo() {
    let path = tmp();
    let mut held = Held::open(Some(path.clone()));
    assert!(held.add("/w/a", Pin::link("a.rs:1", "/w/a/a.rs", 1)));
    assert!(held.add("/w/b", Pin::line("note")));
    let again = Held::open(Some(path.clone()));
    assert_eq!(again.list("/w/a").len(), 1);
    assert_eq!(again.list("/w/b")[0].kind, PinKind::Line);
    assert!(again.list("/w/c").is_empty());
    let mut again = again;
    assert!(again.remove("/w/a", PinKind::Link, "a.rs:1"));
    assert!(Held::open(Some(path)).list("/w/a").is_empty());
}

#[test]
fn invalid_pins_file_is_left_untouched() {
    let path = tmp();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ not json").unwrap();
    let mut held = Held::open(Some(path.clone()));
    assert!(held.list("/w/a").is_empty());
    assert!(held.add("/w/a", Pin::line("x")), "it still works in memory");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
}

#[test]
fn no_state_dir_keeps_pins_in_memory_only() {
    let mut held = Held::open(None);
    assert!(held.add("/w/a", Pin::line("x")));
    assert_eq!(held.list("/w/a").len(), 1);
}
