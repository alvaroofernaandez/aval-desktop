//! Clipboard text as the bytes a program reads.

const START: &[u8] = b"\x1b[200~";
const END: &[u8] = b"\x1b[201~";

/// `bracketed` is mode 2004: the program asked to see a paste as one unit.
///
/// Bracketed, the text goes as typed with no `ESC`, so it cannot end the
/// bracket early or smuggle a sequence. Plain, a newline is the Return key.
pub fn frame(text: &str, bracketed: bool) -> Vec<u8> {
    if text.is_empty() {
        return Vec::new();
    }
    if bracketed {
        let clean: String = text.chars().filter(|&c| c != '\x1b').collect();
        return [START, clean.as_bytes(), END].concat();
    }
    text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
}
