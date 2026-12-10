use aval_desktop_protocol::stream::{Apply, TerminalStream};

#[test]
fn the_first_output_after_subscribe_resets_the_emulator() {
    let mut s = TerminalStream::default();
    assert_eq!(s.output(547_856, b"\nok"), Apply::Reset(b"\nok"));
}

#[test]
fn continuous_seq_feeds_the_bytes() {
    let mut s = TerminalStream::default();
    s.output(0, b"abc");
    assert_eq!(s.output(3, b"de"), Apply::Feed(b"de"));
    assert_eq!(s.output(5, b"f"), Apply::Feed(b"f"));
}

#[test]
fn resync_resets_at_the_next_output() {
    let mut s = TerminalStream::default();
    s.output(0, b"abc");
    s.resync();
    assert_eq!(s.output(4096, b"x"), Apply::Reset(b"x"));
    assert_eq!(s.output(4097, b"y"), Apply::Feed(b"y"));
}

#[test]
fn a_seq_that_skips_ahead_lost_bytes_and_resets() {
    let mut s = TerminalStream::default();
    s.output(0, b"abc");
    assert_eq!(s.output(10, b"z"), Apply::Reset(b"z"));
}

#[test]
fn bytes_already_seen_are_trimmed() {
    let mut s = TerminalStream::default();
    s.output(0, b"abc");
    assert_eq!(s.output(2, b"cde"), Apply::Feed(b"de"));
    assert_eq!(s.output(1, b"bc"), Apply::Skip);
}
