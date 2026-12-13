use aval_desktop_core::panels::{Pin, PinKind, Pins};

fn link(label: &str) -> Pin {
    Pin::link(label, "/w/a/src/x.rs", 7)
}

#[test]
fn a_pin_stays_until_it_is_removed() {
    let mut pins = Pins::default();
    assert!(pins.add("/w/a", link("src/x.rs:7")));
    assert!(pins.add("/w/a", Pin::line("error: boom")));
    assert!(
        !pins.add("/w/a", link("src/x.rs:7")),
        "the same pin twice is one"
    );
    let labels: Vec<&str> = pins.list("/w/a").iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["src/x.rs:7", "error: boom"]);
    assert!(pins.remove("/w/a", PinKind::Link, "src/x.rs:7"));
    assert!(!pins.remove("/w/a", PinKind::Link, "src/x.rs:7"));
    assert_eq!(pins.list("/w/a").len(), 1);
}

#[test]
fn pins_round_trip_per_repo() {
    let mut pins = Pins::default();
    pins.add("/w/a", link("a.rs:1"));
    pins.add("/w/b", Pin::line("other"));
    pins.add("/w/b", Pin::row("rejects_version_2 · 0,64 s"));
    pins.add("/w/b", Pin::table("tabla · 8 filas · 3,74 s"));
    let back = Pins::from_json(Some(&pins.to_json()));
    assert!(back.invalid.is_none());
    assert_eq!(back.pins, pins);
    assert_eq!(back.pins.list("/w/a").len(), 1);
    assert_eq!(back.pins.list("/w/b").len(), 3);
    assert!(back.pins.list("/w/c").is_empty());
    let kinds: Vec<PinKind> = back.pins.list("/w/b").iter().map(|p| p.kind).collect();
    assert_eq!(kinds, [PinKind::Line, PinKind::Row, PinKind::Table]);
}

#[test]
fn a_link_pin_keeps_what_opens_it() {
    let pin = link("src/x.rs:7");
    assert_eq!(
        (pin.path.as_deref(), pin.line),
        (Some("/w/a/src/x.rs"), Some(7))
    );
    let line = Pin::line("text");
    assert_eq!((line.path, line.line), (None, None));
}

#[test]
fn invalid_pins_file_is_empty() {
    for text in [
        "",
        "not json",
        "[1,2]",
        "{\"roots\": 3}",
        "{\"roots\":{\"/a\":[{\"kind\":\"nope\"}]}}",
    ] {
        let loaded = Pins::from_json(Some(text));
        assert!(loaded.pins.list("/a").is_empty(), "{text}");
        assert!(loaded.invalid.is_some(), "{text}");
    }
    let missing = Pins::from_json(None);
    assert!(missing.invalid.is_none());
    assert_eq!(missing.pins, Pins::default());
}
