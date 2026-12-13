//! Where the intro sits in a window: the grid is centred, and the column with the tagline and
//! the buttons never touches the mark or the typed name.

use aval_desktop::features::onboarding::intro::{CELL, GRID, final_frame, layout, mark_left};

/// The settled mark and name, in grid cells: x 6..17 (11 cells), y 16..27 (the name is a line).
const LOCKUP: (f32, f32, f32, f32) = (6.0, 16.0, 17.0, 28.0);
const SIZES: [(f32, f32); 5] = [
    (1000., 700.),
    (1290., 800.),
    (1440., 900.),
    (1920., 1080.),
    (2560., 1440.),
];

#[test]
fn the_grid_is_centred_when_the_window_is_big_enough() {
    let l = layout(1920., 1080.);
    assert_eq!(l.origin.0, (1920. - f32::from(GRID.0) * CELL) / 2.);
    assert_eq!(l.origin.1, (1080. - f32::from(GRID.1) * CELL) / 2.);
}

#[test]
fn the_column_clears_the_lockup_and_fits_the_window() {
    for (w, h) in SIZES {
        let l = layout(w, h);
        let lockup_right = l.origin.0 + LOCKUP.2 * CELL;
        assert!(l.column.0 > lockup_right, "{w}x{h}: column {:?}", l.column);
        assert!(
            l.column.0 + l.column.1 <= w,
            "{w}x{h}: column {:?}",
            l.column
        );
        assert!(l.column.1 >= 400., "{w}x{h}: column {:?}", l.column);
    }
}

#[test]
fn the_lockup_stays_inside_the_window() {
    for (w, h) in SIZES {
        let l = layout(w, h);
        assert!(l.origin.0 + LOCKUP.0 * CELL >= 0., "{w}x{h}");
        assert!(l.origin.1 + LOCKUP.1 * CELL >= 0., "{w}x{h}");
        assert!(l.origin.1 + LOCKUP.3 * CELL <= h, "{w}x{h}");
    }
}

#[test]
fn the_name_starts_under_the_settled_mark() {
    assert_eq!(mark_left(&final_frame()), LOCKUP.0);
}
