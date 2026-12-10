use aval_desktop::features::terminal::keys::encode;
use gpui::{Keystroke, Modifiers};

fn ks(key: &str, key_char: Option<&str>, modifiers: Modifiers) -> Keystroke {
    Keystroke {
        modifiers,
        key: key.into(),
        key_char: key_char.map(Into::into),
    }
}

fn plain(key: &str) -> Keystroke {
    ks(key, None, Modifiers::default())
}

#[test]
fn keys_encode_for_the_shell() {
    let ctrl = Modifiers {
        control: true,
        ..Default::default()
    };
    let alt = Modifiers {
        alt: true,
        ..Default::default()
    };
    let cmd = Modifiers {
        platform: true,
        ..Default::default()
    };
    let text = |key: &str, ch: &str| ks(key, Some(ch), Modifiers::default());
    let cases: Vec<(Keystroke, bool, Option<&[u8]>)> = vec![
        (text("a", "a"), false, Some(b"a")),
        (text("n", "ñ"), false, Some("ñ".as_bytes())),
        (plain("enter"), false, Some(b"\r")),
        (plain("backspace"), false, Some(&[0x7f])),
        (plain("escape"), false, Some(&[0x1b])),
        (plain("tab"), false, Some(b"\t")),
        (plain("up"), false, Some(b"\x1b[A")),
        (plain("up"), true, Some(b"\x1bOA")),
        (plain("left"), false, Some(b"\x1b[D")),
        (plain("delete"), false, Some(b"\x1b[3~")),
        (ks("c", None, ctrl), false, Some(&[3])),
        (ks("d", None, ctrl), false, Some(&[4])),
        (ks("b", None, alt), false, Some(b"\x1bb")),
        (ks("v", Some("v"), cmd), false, None),
    ];
    for (key, app_cursor, want) in cases {
        assert_eq!(encode(&key, app_cursor).as_deref(), want, "{key:?}");
    }
}
