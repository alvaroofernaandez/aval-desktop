//! The one-line field's editing: typed characters and Backspace, nothing else.

use aval_desktop::features::settings::field::edit;
use gpui::{Keystroke, Modifiers};

fn key(key: &str, key_char: Option<&str>, modifiers: Modifiers) -> Keystroke {
    Keystroke {
        modifiers,
        key: key.to_string(),
        key_char: key_char.map(str::to_string),
    }
}

fn typed(c: &str) -> Keystroke {
    key(c, Some(c), Modifiers::default())
}

#[test]
fn typing_appends_and_backspace_removes_one_character() {
    let mut text = String::new();
    for c in ["t", "a", "m", "a", "ñ"] {
        assert!(edit(&mut text, &typed(c)));
    }
    assert_eq!(text, "tamañ");
    assert!(edit(
        &mut text,
        &key("backspace", None, Modifiers::default())
    ));
    assert_eq!(text, "tama");
}

#[test]
fn shortcuts_and_keys_without_a_character_change_nothing() {
    let mut text = "aval".to_string();
    let command = Modifiers {
        platform: true,
        ..Default::default()
    };
    assert!(!edit(&mut text, &key("a", Some("a"), command)));
    assert!(!edit(&mut text, &key("escape", None, Modifiers::default())));
    assert!(!edit(
        &mut text,
        &key("enter", Some("\n"), Modifiers::default())
    ));
    assert_eq!(text, "aval");
    let mut empty = String::new();
    assert!(!edit(
        &mut empty,
        &key("backspace", None, Modifiers::default())
    ));
}
