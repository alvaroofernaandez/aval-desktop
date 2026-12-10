use aval_desktop::features::terminal::paint::{self, Cursor};
use aval_desktop::features::terminal::screen::{Screen, Size};
use aval_desktop::theme::ansi::{Resolver, TermColor};
use aval_desktop::theme::palette;
use aval_desktop_core::settings::Theme;
use gpui::WindowAppearance;

fn resolver() -> Resolver {
    Resolver::new(&palette(Theme::Dark, WindowAppearance::Dark))
}

fn screen(bytes: &[u8]) -> Screen {
    let mut s = Screen::new(Size { cols: 8, rows: 3 });
    s.feed(bytes);
    s
}

#[test]
fn cells_become_runs_with_resolved_colours() {
    let r = resolver();
    // red "ab", plain "c", bold "d", inverse "e".
    let s = screen(b"\x1b[31mab\x1b[0mc\x1b[1md\x1b[0m\x1b[7me");
    let rows = paint::rows(&s, &r);
    let row = &rows[0];
    assert_eq!(row.text, "abcde   ");
    let lens: Vec<(usize, bool)> = row.runs.iter().map(|x| (x.len, x.bold)).collect();
    assert_eq!(
        lens,
        [(2, false), (1, false), (1, true), (1, false), (3, false)]
    );
    assert_eq!(row.runs[0].fg, r.resolve(TermColor::Indexed(1)));
    assert_eq!(row.runs[1].fg, r.resolve(TermColor::Foreground));
    // Only the inverse cell paints a background: the default one is the pane's.
    assert_eq!(row.bgs.len(), 1);
    assert_eq!((row.bgs[0].col, row.bgs[0].cols), (4, 1));
    assert_eq!(row.bgs[0].color, r.resolve(TermColor::Foreground));
    assert_eq!(row.runs[3].fg, r.resolve(TermColor::Background));
}

#[test]
fn a_wide_char_fills_two_columns() {
    let rows = paint::rows(&screen("中a".as_bytes()), &resolver());
    assert_eq!(rows[0].text.chars().count(), 8);
    assert_eq!(rows[0].text.chars().take(3).collect::<String>(), "中 a");
}

#[test]
fn the_cursor_follows_the_screen_and_hides_with_the_mode() {
    assert_eq!(
        paint::cursor(&screen(b"ab\r\nc")),
        Some(Cursor { col: 1, row: 1 })
    );
    assert_eq!(paint::cursor(&screen(b"ab\x1b[?25l")), None);
}

#[test]
fn app_cursor_mode_reaches_the_arrow_keys() {
    assert!(!screen(b"").app_cursor());
    assert!(screen(b"\x1b[?1h").app_cursor());
}
