//! Which rows of the diff are drawn, so a 2,000-line file costs a screenful (#6).

use aval_desktop::features::review::layout::{
    CARD, EDITOR, HEAD, ROW, height, scroll_into_view, window,
};
use aval_desktop_core::review::Kind;

#[test]
fn a_row_is_as_tall_as_the_board_draws_it() {
    assert_eq!(height(Kind::Hunk, false, false), HEAD);
    assert_eq!(height(Kind::Add, false, false), ROW);
    assert_eq!(height(Kind::Add, true, false), ROW + CARD);
    assert_eq!(height(Kind::Add, false, true), ROW + EDITOR);
    assert_eq!(
        height(Kind::Add, true, true),
        ROW + EDITOR,
        "the box replaces the card"
    );
    assert_eq!((HEAD, ROW, CARD, EDITOR), (24., 20., 44., 134.));
}

#[test]
fn only_the_rows_in_view_are_drawn() {
    let heights = vec![20.; 2000];
    let w = window(&heights, 0., 100.);
    assert_eq!((w.first, w.end, w.before), (0, 5, 0.));
    assert_eq!(w.total, 40_000.);

    let w = window(&heights, 1010., 100.);
    assert_eq!(w.first, 50, "row 50 spans 1000..1020");
    assert_eq!(w.before, 1000.);
    assert_eq!(w.end, 56, "up to the row that crosses 1110");
}

#[test]
fn rows_of_different_heights_and_the_end_of_the_file() {
    let heights = [24., 20., 64., 20.];
    let w = window(&heights, 30., 40.);
    assert_eq!((w.first, w.end, w.before), (1, 3, 24.));
    let w = window(&heights, 1000., 40.);
    assert_eq!(w.end, 4);
    assert!(w.first <= w.end);
    assert!(window(&[], 0., 40.).end == 0);
}

#[test]
fn moving_the_line_scrolls_the_least_that_shows_it() {
    let heights = vec![20.; 100];
    assert_eq!(
        scroll_into_view(&heights, 3, 0., 100.),
        0.,
        "already in view"
    );
    assert_eq!(
        scroll_into_view(&heights, 10, 0., 100.),
        120.,
        "below: its bottom meets the edge"
    );
    assert_eq!(
        scroll_into_view(&heights, 2, 200., 100.),
        40.,
        "above: its top meets the edge"
    );
}

#[test]
fn a_2000_row_file_windows_and_follows_a_move_within_a_frame() {
    let heights: Vec<f32> = (0..2000)
        .map(|i| {
            height(
                if i % 50 == 0 { Kind::Hunk } else { Kind::Add },
                i % 97 == 0,
                false,
            )
        })
        .collect();
    let started = std::time::Instant::now();
    let top = scroll_into_view(&heights, 1500, 0., 682.);
    let w = window(&heights, top, 682.);
    let took = started.elapsed();
    assert!(w.end - w.first < 60, "{} rows drawn", w.end - w.first);
    assert!(w.first <= 1500 && 1500 < w.end, "the moved row is drawn");
    assert!(took.as_millis() < 16, "a move took {took:?}");
}
