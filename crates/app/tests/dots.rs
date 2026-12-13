//! The dot field (Motion board): an 11 x 9 grid with a light that sweeps up in 4 s.

use aval_desktop::theme::colors::{DARK, LIGHT};
use aval_desktop::theme::dots::{
    BASE_ALPHA, COLS, ROWS, Sweep, alpha, row_y, sweep_level, sweep_on,
};
use aval_desktop::theme::motion::MOTION;

#[test]
fn the_grid_is_eleven_by_nine_like_the_led() {
    assert_eq!((COLS, ROWS), (11, 9));
    assert_eq!(
        (
            aval_desktop::theme::led::COLS,
            aval_desktop::theme::led::ROWS
        ),
        (11, 9)
    );
}

#[test]
fn the_sweep_runs_the_dot_sweep_token() {
    assert_eq!(MOTION.dot_sweep.ms, 4000);
    for row in 0..ROWS {
        assert_eq!(
            sweep_level(row_y(row), 0),
            sweep_level(row_y(row), MOTION.dot_sweep.ms),
            "row {row} loops"
        );
    }
}

/// The row the light is brightest on at `t_ms`.
fn brightest(t_ms: u64) -> u8 {
    (0..ROWS)
        .max_by(|a, b| sweep_level(row_y(*a), t_ms).total_cmp(&sweep_level(row_y(*b), t_ms)))
        .unwrap()
}

#[test]
fn the_light_rises_from_the_bottom_to_the_top() {
    let rows: Vec<u8> = (0..=4).map(|n| brightest(n * 500)).collect();
    assert_eq!(rows[0], ROWS - 1, "it starts at the bottom");
    assert!(rows.windows(2).all(|w| w[1] <= w[0]), "{rows:?} only rises");
    assert!(rows[4] <= 1, "{rows:?} reaches the top");
    // It is a soft band, not the whole grid: the far end stays dark.
    assert_eq!(sweep_level(row_y(0), 0), 0.0);
    assert!(sweep_level(row_y(ROWS - 1), 0) > 0.8);
}

#[test]
fn a_dot_is_base_alpha_until_the_light_passes() {
    let on = Sweep::On;
    assert_eq!(alpha(0, 0, &DARK, Sweep::Off), BASE_ALPHA);
    assert!(
        (alpha(0, 0, &DARK, on) - BASE_ALPHA).abs() < 1e-5,
        "row 0 is dark at t=0"
    );
    let lit = alpha(ROWS - 1, 0, &DARK, on);
    let lit_light = alpha(ROWS - 1, 0, &LIGHT, on);
    assert!(lit > 0.4 && lit < 0.7, "{lit}");
    assert!(lit_light < lit, "light theme peaks at .45, dark at .55");
}

#[test]
fn the_sweep_is_off_when_reduced_idle_or_behind_text() {
    assert!(sweep_on(false, false, false));
    assert!(!sweep_on(true, false, false), "reduced motion");
    assert!(!sweep_on(false, true, false), "idle");
    assert!(!sweep_on(false, false, true), "never behind text");
}
