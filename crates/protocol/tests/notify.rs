use std::path::PathBuf;

use aval_desktop_protocol::notify::{Dnd, notify_path, parse_dnd, read_dnd};

const SAMPLE: &str = include_str!("fixtures/notify.toml");

#[test]
fn dnd_sample_parses() {
    assert_eq!(
        parse_dnd(SAMPLE),
        Some(Dnd {
            start: "22:00".into(),
            end: "07:30".into()
        })
    );
}

#[test]
fn a_file_without_dnd_or_with_bad_toml_has_none() {
    assert_eq!(parse_dnd("[sound]\nenabled = true\n"), None);
    assert_eq!(parse_dnd("[dnd]\nstart = \"22:00\"\n"), None);
    assert_eq!(parse_dnd("[dnd]\nstart = 22\nend = 7\n"), None);
    assert_eq!(parse_dnd("[dnd\n"), None);
    assert_eq!(parse_dnd(""), None);
}

#[test]
fn a_missing_file_has_none_and_a_real_one_reads() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(read_dnd(&dir.path().join("notify.toml")), None);
    let file = dir.path().join("notify.toml");
    std::fs::write(&file, SAMPLE).unwrap();
    assert_eq!(read_dnd(&file).map(|d| d.end), Some("07:30".to_string()));
}

#[test]
fn the_file_sits_in_the_config_home() {
    let var = |k: &str| match k {
        "XDG_CONFIG_HOME" => Some("/c".to_string()),
        "HOME" => Some("/h".to_string()),
        _ => None,
    };
    assert_eq!(notify_path(var), Some(PathBuf::from("/c/aval/notify.toml")));
    let home = |k: &str| (k == "HOME").then(|| "/h".to_string());
    assert_eq!(
        notify_path(home),
        Some(PathBuf::from("/h/.config/aval/notify.toml"))
    );
    let rel = |k: &str| match k {
        "XDG_CONFIG_HOME" => Some("rel".to_string()),
        "HOME" => Some("/h".to_string()),
        _ => None,
    };
    assert_eq!(
        notify_path(rel),
        Some(PathBuf::from("/h/.config/aval/notify.toml"))
    );
}
