//! A GPUI keystroke to the bytes a shell expects.

use gpui::Keystroke;

/// `app_cursor` is the DECCKM mode: arrows send `ESC O x` instead of `ESC [ x`.
/// `None` for a key that sends nothing, such as a Cmd shortcut.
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
    let named = match ks.key.as_str() {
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
        None if m.control => match single_ascii(&ks.key)? {
            c @ b'a'..=b'z' => vec![c - b'a' + 1],
            c @ (b'[' | b'\\' | b']') => vec![c - b'@'],
            _ => return None,
        },
        None => match &ks.key_char {
            // On macOS, option composes characters; send them as typed.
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
