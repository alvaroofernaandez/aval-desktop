//! A GPUI keystroke to the bytes a PTY expects.

use gpui::Keystroke;

/// `app_cursor` is the DECCKM mode: arrows send `ESC O x` instead of `ESC [ x`.
pub fn encode(ks: &Keystroke, app_cursor: bool) -> Option<Vec<u8>> {
    let m = &ks.modifiers;
    if m.platform {
        return None;
    }
    let arrow = |c: u8| {
        Some(if app_cursor {
            vec![0x1b, b'O', c]
        } else {
            vec![0x1b, b'[', c]
        })
    };
    let named: Option<Vec<u8>> = match ks.key.as_str() {
        "enter" => Some(b"\r".to_vec()),
        "backspace" => Some(vec![0x7f]),
        "escape" => Some(vec![0x1b]),
        "tab" if m.shift => Some(b"\x1b[Z".to_vec()),
        "tab" => Some(b"\t".to_vec()),
        "up" => arrow(b'A'),
        "down" => arrow(b'B'),
        "right" => arrow(b'C'),
        "left" => arrow(b'D'),
        "home" => Some(b"\x1b[H".to_vec()),
        "end" => Some(b"\x1b[F".to_vec()),
        "pageup" => Some(b"\x1b[5~".to_vec()),
        "pagedown" => Some(b"\x1b[6~".to_vec()),
        "delete" => Some(b"\x1b[3~".to_vec()),
        "space" if m.control => Some(vec![0]),
        _ => None,
    };
    let mut bytes = match named {
        Some(b) => b,
        None if m.control => {
            let c = single_ascii(&ks.key)?;
            match c {
                b'a'..=b'z' => vec![c - b'a' + 1],
                b'[' | b'\\' | b']' => vec![c - b'@'],
                _ => return None,
            }
        }
        None => match &ks.key_char {
            // On macOS, option composes characters (ß); send them as typed.
            Some(ch) => return Some(ch.as_bytes().to_vec()),
            None if ks.key == "space" => b" ".to_vec(),
            None => vec![single_ascii(&ks.key)?],
        },
    };
    if m.alt {
        bytes.insert(0, 0x1b);
    }
    Some(bytes)
}

fn single_ascii(key: &str) -> Option<u8> {
    match key.as_bytes() {
        [c] if c.is_ascii() => Some(*c),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Modifiers;

    fn ks(key: &str, key_char: Option<&str>, m: Modifiers) -> Keystroke {
        Keystroke {
            modifiers: m,
            key: key.into(),
            key_char: key_char.map(Into::into),
        }
    }

    fn plain(key: &str, ch: &str) -> Keystroke {
        ks(key, Some(ch), Modifiers::default())
    }

    #[test]
    fn text_sends_its_character() {
        assert_eq!(encode(&plain("a", "a"), false), Some(b"a".to_vec()));
        assert_eq!(
            encode(&plain("n", "ñ"), false),
            Some("ñ".as_bytes().to_vec())
        );
    }

    #[test]
    fn named_keys() {
        let none = Modifiers::default();
        assert_eq!(
            encode(&ks("enter", None, none), false),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            encode(&ks("backspace", None, none), false),
            Some(vec![0x7f])
        );
        assert_eq!(encode(&ks("escape", None, none), false), Some(vec![0x1b]));
        assert_eq!(encode(&ks("tab", None, none), false), Some(b"\t".to_vec()));
    }

    #[test]
    fn ctrl_letter_is_a_control_byte() {
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        assert_eq!(encode(&ks("c", None, ctrl), false), Some(vec![3]));
        assert_eq!(encode(&ks("d", None, ctrl), false), Some(vec![4]));
    }

    #[test]
    fn alt_prefixes_escape() {
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        assert_eq!(encode(&ks("b", None, alt), false), Some(b"\x1bb".to_vec()));
    }

    #[test]
    fn arrows_follow_cursor_mode() {
        let none = Modifiers::default();
        assert_eq!(
            encode(&ks("up", None, none), false),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            encode(&ks("up", None, none), true),
            Some(b"\x1bOA".to_vec())
        );
        assert_eq!(
            encode(&ks("left", None, none), false),
            Some(b"\x1b[D".to_vec())
        );
    }

    #[test]
    fn cmd_shortcuts_are_not_sent() {
        let cmd = Modifiers {
            platform: true,
            ..Default::default()
        };
        assert_eq!(encode(&ks("v", Some("v"), cmd), false), None);
    }
}
