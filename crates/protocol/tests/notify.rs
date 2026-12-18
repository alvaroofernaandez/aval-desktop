use std::path::PathBuf;

use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::notify::{
    Dnd, NotifyGet, NotifySet, NotifySettings, Sound, notify_path, parse_dnd, read_dnd,
};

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

fn fixture(name: &str) -> Script {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.jsonl"));
    Script::load(&path).unwrap()
}

#[test]
fn notify_settings_decode_with_and_without_dnd() {
    let with: NotifySettings = serde_json::from_str(
        r#"{"sound":{"enabled":true,"blocked":"Ping","done":"Glass"},"dnd":{"start":"22:00","end":"07:30"},"path":"/c/notify.toml"}"#,
    )
    .unwrap();
    assert!(with.sound.enabled);
    assert_eq!(
        (with.sound.blocked.as_str(), with.sound.done.as_str()),
        ("Ping", "Glass")
    );
    assert_eq!(with.dnd.map(|d| d.end), Some("07:30".to_string()));
    assert_eq!(with.path, "/c/notify.toml");
    let without: NotifySettings = serde_json::from_str(
        r#"{"sound":{"enabled":false,"blocked":"a","done":"b"},"dnd":null,"path":"p"}"#,
    )
    .unwrap();
    assert_eq!(without.dnd, None);
    assert!(!without.sound.enabled);
}

#[test]
fn notify_set_encodes_a_null_dnd_when_absent() {
    let settings = NotifySettings {
        sound: Sound {
            enabled: true,
            blocked: "Ping".into(),
            done: "Glass".into(),
        },
        dnd: None,
        path: String::new(),
    };
    let json = serde_json::to_value(NotifySet(settings)).unwrap();
    assert_eq!(json["sound"]["enabled"], true);
    assert_eq!(json["sound"]["blocked"], "Ping");
    assert!(json["dnd"].is_null() && json.get("dnd").is_some());
}

#[test]
fn hello_lists_the_methods_and_both_calls_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("notify")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(conn.hello().methods, ["hello", "notify.get", "notify.set"]);
    let mut got = conn.call(&NotifyGet {}).unwrap();
    assert_eq!(got.dnd.as_ref().map(|d| d.start.as_str()), Some("22:00"));
    got.sound.enabled = true;
    got.dnd = None;
    let stored = conn.call(&NotifySet(got)).unwrap();
    assert!(stored.sound.enabled);
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn notify_changed_decodes_with_and_without_dnd() {
    use aval_desktop_protocol::events::Event;
    let sound = r#"{"enabled":true,"blocked":"Ping","done":"Glass"}"#;
    let with: Event = serde_json::from_str(&format!(
        r#"{{"event":"notify.changed","notify":{{"sound":{sound},"dnd":{{"start":"22:00","end":"07:30"}},"path":"/c/notify.toml"}}}}"#
    ))
    .unwrap();
    let Event::NotifyChanged { notify } = with else {
        panic!("not a notify.changed: {with:?}");
    };
    assert!(notify.sound.enabled);
    assert_eq!(notify.dnd.map(|d| d.end), Some("07:30".to_string()));
    let without: Event = serde_json::from_str(&format!(
        r#"{{"event":"notify.changed","notify":{{"sound":{sound},"dnd":null,"path":"/c/notify.toml"}}}}"#
    ))
    .unwrap();
    let Event::NotifyChanged { notify } = without else {
        panic!("not a notify.changed: {without:?}");
    };
    assert_eq!((notify.dnd, notify.path.as_str()), (None, "/c/notify.toml"));
}

#[test]
fn hello_lists_the_events() {
    let hello: aval_desktop_protocol::types::Hello = serde_json::from_str(
        r#"{"version":1,"events":["agent.state","notify.changed"]}"#,
    )
    .unwrap();
    assert_eq!(hello.events, ["agent.state", "notify.changed"]);
}
