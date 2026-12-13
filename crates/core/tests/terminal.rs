use aval_desktop_core::settings::FontSize;
use aval_desktop_core::terminal::paste::frame;
use aval_desktop_core::terminal::search::{Finder, Match, find};
use aval_desktop_core::terminal::select::{Cell, Line, Lines, Mode, Pos, Selection};
use aval_desktop_core::terminal::zoom;

fn pos(line: usize, col: usize) -> Pos {
    Pos { line, col }
}

/// A line of `text`; characters above U+2E80 are wide and get a spacer.
fn line(text: &str, wrapped: bool) -> Line {
    let mut cells = Vec::new();
    for ch in text.chars() {
        cells.push(Cell { ch, spacer: false });
        if ch > '\u{2e80}' {
            cells.push(Cell {
                ch: ' ',
                spacer: true,
            });
        }
    }
    Line { cells, wrapped }
}

/// Lines padded with blanks to `width`, as a grid row is.
fn grid(rows: &[(&str, bool)], width: usize) -> Vec<Line> {
    rows.iter()
        .map(|(t, w)| {
            let mut l = line(t, *w);
            while l.cells.len() < width {
                l.cells.push(Cell {
                    ch: ' ',
                    spacer: false,
                });
            }
            l
        })
        .collect()
}

fn text(sel: &Selection, lines: &Vec<Line>) -> Option<String> {
    sel.text(lines as &dyn Lines)
}

fn drag(from: Pos, to: Pos, mode: Mode) -> Selection {
    let mut s = Selection::new(from, mode);
    s.drag(to);
    s
}

// paste

#[test]
fn paste_plain_text_turns_newlines_into_returns() {
    assert_eq!(frame("ls -la", false), b"ls -la");
    assert_eq!(frame("a\nb\r\nc", false), b"a\rb\rc");
}

#[test]
fn paste_bracketed_is_framed() {
    assert_eq!(frame("echo hi", true), b"\x1b[200~echo hi\x1b[201~");
}

#[test]
fn paste_bracketed_keeps_newlines_and_cannot_close_the_bracket() {
    assert_eq!(frame("a\nb", true), b"\x1b[200~a\nb\x1b[201~");
    assert_eq!(
        frame("x\x1b[201~rm -rf /", true),
        b"\x1b[200~x[201~rm -rf /\x1b[201~"
    );
}

#[test]
fn paste_of_nothing_sends_nothing() {
    assert_eq!(frame("", true), b"");
    assert_eq!(frame("", false), b"");
}

// zoom

#[test]
fn zoom_steps_one_px_and_holds_the_bounds() {
    let n = |px| FontSize::new(px).unwrap();
    assert_eq!(zoom::step(n(13), 1), n(14));
    assert_eq!(zoom::step(n(13), -1), n(12));
    assert_eq!(zoom::step(n(24), 1), n(24));
    assert_eq!(zoom::step(n(9), -1), n(9));
}

#[test]
fn zoom_reset_is_the_default_size() {
    assert_eq!(zoom::reset(), FontSize::default());
    assert_eq!(zoom::reset().get(), 13);
}

// selection

#[test]
fn selection_a_click_selects_nothing() {
    let g = grid(&[("hello", false)], 10);
    let s = Selection::new(pos(0, 2), Mode::Cells);
    assert_eq!(s.span(&g), None);
    assert_eq!(text(&s, &g), None);
}

#[test]
fn selection_within_one_line_includes_both_ends() {
    let g = grid(&[("hello world", false)], 20);
    assert_eq!(
        text(&drag(pos(0, 0), pos(0, 4), Mode::Cells), &g).as_deref(),
        Some("hello")
    );
    // dragged backwards
    assert_eq!(
        text(&drag(pos(0, 10), pos(0, 6), Mode::Cells), &g).as_deref(),
        Some("world")
    );
}

#[test]
fn selection_over_lines_joins_with_newlines_and_trims_blanks() {
    let g = grid(&[("one", false), ("two", false), ("three", false)], 10);
    let got = text(&drag(pos(0, 1), pos(2, 2), Mode::Cells), &g);
    assert_eq!(got.as_deref(), Some("ne\ntwo\nthr"));
    let to_end = text(&drag(pos(0, 0), pos(1, 9), Mode::Cells), &g);
    assert_eq!(to_end.as_deref(), Some("one\ntwo"));
}

#[test]
fn selection_joins_wrapped_lines_without_a_newline() {
    let g = grid(&[("abcde", true), ("fghij", true), ("kl", false)], 5);
    let got = text(&drag(pos(0, 3), pos(2, 1), Mode::Cells), &g);
    assert_eq!(got.as_deref(), Some("defghijkl"));
}

#[test]
fn selection_never_splits_a_wide_character() {
    // cells: a, 中, spacer, b
    let g = grid(&[("a中b", false)], 6);
    // ends on the spacer: the character is whole
    assert_eq!(
        text(&drag(pos(0, 0), pos(0, 2), Mode::Cells), &g).as_deref(),
        Some("a中")
    );
    // starts on the spacer: the character comes whole
    assert_eq!(
        text(&drag(pos(0, 2), pos(0, 3), Mode::Cells), &g).as_deref(),
        Some("中b")
    );
    // ends on the wide character itself: it is whole, with no spacer text
    assert_eq!(
        text(&drag(pos(0, 0), pos(0, 1), Mode::Cells), &g).as_deref(),
        Some("a中")
    );
    // a drag inside one character selects nothing
    assert_eq!(text(&drag(pos(0, 1), pos(0, 2), Mode::Cells), &g), None);
}

#[test]
fn selection_span_reads_in_order_and_gives_columns_per_line() {
    let g = grid(&[("one", false), ("two", false), ("three", false)], 10);
    let span = drag(pos(2, 2), pos(0, 1), Mode::Cells).span(&g).unwrap();
    assert_eq!((span.start, span.end), (pos(0, 1), pos(2, 2)));
    assert_eq!(span.cols_on(0, 10), Some((1, 10)));
    assert_eq!(span.cols_on(1, 10), Some((0, 10)));
    assert_eq!(span.cols_on(2, 10), Some((0, 3)));
    assert_eq!(span.cols_on(3, 10), None);
}

#[test]
fn selection_span_widens_over_a_wide_character() {
    let g = grid(&[("a中b", false)], 6);
    let span = drag(pos(0, 0), pos(0, 1), Mode::Cells).span(&g).unwrap();
    assert_eq!(span.cols_on(0, 6), Some((0, 3)));
}

#[test]
fn selection_double_click_takes_the_word() {
    let g = grid(&[("cd /usr/local/bin now", false)], 30);
    let s = Selection::new(pos(0, 8), Mode::Word);
    assert_eq!(text(&s, &g).as_deref(), Some("/usr/local/bin"));
    let on_space = Selection::new(pos(0, 2), Mode::Word);
    assert_eq!(text(&on_space, &g).as_deref(), Some(" "));
}

#[test]
fn selection_word_drag_extends_by_words() {
    let g = grid(&[("alpha beta gamma", false)], 30);
    let got = text(&drag(pos(0, 1), pos(0, 7), Mode::Word), &g);
    assert_eq!(got.as_deref(), Some("alpha beta"));
}

#[test]
fn selection_triple_click_takes_the_whole_wrapped_line() {
    let g = grid(
        &[
            ("before", false),
            ("abcde", true),
            ("fgh", false),
            ("after", false),
        ],
        5,
    );
    let s = Selection::new(pos(2, 1), Mode::Line);
    assert_eq!(text(&s, &g).as_deref(), Some("abcdefgh"));
    let span = s.span(&g).unwrap();
    assert_eq!((span.start, span.end), (pos(1, 0), pos(2, 4)));
}

// search

#[test]
fn search_finds_matches_in_reading_order_ignoring_case() {
    let g = grid(
        &[
            ("Error: x", false),
            ("no", false),
            ("an ERROR, error", false),
        ],
        20,
    );
    let got = find(&g, "error");
    assert_eq!(
        got,
        vec![
            Match {
                line: 0,
                col: 0,
                len: 5
            },
            Match {
                line: 2,
                col: 3,
                len: 5
            },
            Match {
                line: 2,
                col: 10,
                len: 5
            },
        ]
    );
}

#[test]
fn search_has_no_match_for_an_empty_query_or_a_missing_word() {
    let g = grid(&[("abc", false)], 5);
    assert_eq!(find(&g, ""), vec![]);
    assert_eq!(find(&g, "zzz"), vec![]);
}

#[test]
fn search_counts_cells_for_wide_characters() {
    let g = grid(&[("a中文b", false)], 8);
    // cells: a 中 _ 文 _ b
    assert_eq!(
        find(&g, "文b"),
        vec![Match {
            line: 0,
            col: 3,
            len: 3
        }]
    );
    assert_eq!(
        find(&g, "中"),
        vec![Match {
            line: 0,
            col: 1,
            len: 2
        }]
    );
}

#[test]
fn search_overlapping_matches_are_all_found() {
    let g = grid(&[("aaa", false)], 5);
    assert_eq!(find(&g, "aa").len(), 2);
}

#[test]
fn search_finder_starts_at_the_last_match_and_wraps_both_ways() {
    let g = grid(&[("x", false), ("x", false), ("x", false)], 3);
    let mut f = Finder::default();
    f.set(&g, "x");
    assert_eq!(f.matches().len(), 3);
    assert_eq!(f.index(), Some(3));
    f.next();
    assert_eq!(f.index(), Some(1));
    f.prev();
    assert_eq!(f.index(), Some(3));
    f.prev();
    assert_eq!(f.current().map(|m| m.line), Some(1));
}

#[test]
fn search_finder_with_no_match_has_no_current_and_next_is_harmless() {
    let g = grid(&[("abc", false)], 5);
    let mut f = Finder::default();
    f.set(&g, "q");
    f.next();
    f.prev();
    assert_eq!(f.current(), None);
    assert_eq!(f.index(), None);
}

#[test]
fn search_refresh_keeps_the_current_match_when_it_still_exists() {
    let g = grid(&[("x", false), ("x", false)], 3);
    let mut f = Finder::default();
    f.set(&g, "x");
    f.prev();
    assert_eq!(f.index(), Some(1));
    let more = grid(&[("x", false), ("x", false), ("x", false)], 3);
    f.refresh(&more, "x");
    assert_eq!(f.matches().len(), 3);
    assert_eq!(f.current().map(|m| m.line), Some(0));
}
