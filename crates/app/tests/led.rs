//! The LED grid equals the Led board for six states and three sizes.

use aval_desktop::theme::colors::{DARK, LIGHT};
use aval_desktop::theme::led::{
    Anim, COLS, Cell, LedSize, LedState, OFF_OPACITY, ROWS, cells, led_frame,
};
use serde_json::Value;

const BOARD: &str = include_str!("../../../design/canvas/Led.dc.html");
const TOKENS: &str = include_str!("../../../design/tokens.json");

const STATES: [LedState; 6] = [
    LedState::Idle,
    LedState::Thinking,
    LedState::Tool,
    LedState::Waiting,
    LedState::Done,
    LedState::Error,
];

/// The board's dot art: `const rows = [...]`, each row sliced to columns 2..13.
fn board_rows() -> Vec<String> {
    let line = BOARD
        .lines()
        .find(|l| l.contains("const rows = ["))
        .unwrap();
    line.split('\'')
        .skip(1)
        .step_by(2)
        .map(|row| row[2..13].to_string())
        .collect()
}

#[test]
fn lit_cells_equal_the_board_dot_art() {
    let rows = board_rows();
    assert_eq!((rows.len(), rows[0].len()), (ROWS as usize, COLS as usize));
    for state in STATES {
        let grid = cells(state, &DARK);
        assert_eq!(grid.len(), 99, "{state:?}");
        for c in &grid {
            let on = rows[c.row as usize].as_bytes()[c.col as usize] == b'#';
            assert_eq!(c.lit, on, "{state:?} cell {},{}", c.col, c.row);
            assert_eq!(c.opacity, if on { 1.0 } else { OFF_OPACITY });
        }
    }
}

#[test]
fn each_state_lights_in_its_colour() {
    for (colors, theme) in [(&DARK, "dark"), (&LIGHT, "light")] {
        for (state, want) in [
            (LedState::Idle, colors.fg),
            (LedState::Thinking, colors.fg),
            (LedState::Tool, colors.fg),
            (LedState::Waiting, colors.warn),
            (LedState::Done, colors.ok),
            (LedState::Error, colors.fail),
        ] {
            for c in cells(state, colors) {
                assert_eq!(
                    c.color,
                    if c.lit { want } else { colors.fg },
                    "{theme} {state:?}"
                );
            }
        }
    }
}

#[test]
fn loops_and_delays_follow_the_board() {
    let lit = |state| {
        cells(state, &DARK)
            .into_iter()
            .filter(|c| c.lit)
            .collect::<Vec<_>>()
    };
    for c in lit(LedState::Idle) {
        let cursor = c.row == 8 && c.col >= 8;
        assert_eq!(c.anim, if cursor { Anim::Blink } else { Anim::None });
    }
    for c in lit(LedState::Thinking) {
        assert_eq!(
            (c.anim, c.delay_ms),
            (Anim::Wave, (u32::from(c.col) + u32::from(c.row)) * 70)
        );
    }
    for (k, c) in lit(LedState::Tool).into_iter().enumerate() {
        assert_eq!((c.anim, c.delay_ms), (Anim::Fill, k as u32 * 55));
    }
    assert!(lit(LedState::Waiting).iter().all(|c| c.anim == Anim::Pulse));
    for state in [LedState::Done, LedState::Error] {
        assert!(lit(state).iter().all(|c| c.anim == Anim::None));
    }
}

#[test]
fn sizes_and_off_opacity_equal_tokens_json() {
    let tokens: Value = serde_json::from_str(TOKENS).unwrap();
    let led = &tokens["led"];
    assert_eq!(
        f64::from(OFF_OPACITY) as f32,
        led["offOpacity"].as_f64().unwrap() as f32
    );
    assert_eq!(
        (u64::from(COLS), u64::from(ROWS)),
        (
            led["cells"]["cols"].as_u64().unwrap(),
            led["cells"]["rows"].as_u64().unwrap()
        )
    );
    for (size, key, radius) in [
        (LedSize::Sm, "sm", 0.375),
        (LedSize::Md, "md", 0.367),
        (LedSize::Lg, "lg", 0.375),
    ] {
        let wh = &led["sizes"][key];
        assert_eq!(
            size.px(),
            (
                wh[0].as_f64().unwrap() as f32,
                wh[1].as_f64().unwrap() as f32
            ),
            "{key}"
        );
        assert_eq!(size.radius(), radius, "{key}: the board's dot radius");
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn loop_opacity_follows_the_board_keyframes() {
    assert_eq!(
        [Anim::Blink, Anim::Wave, Anim::Fill, Anim::Pulse].map(Anim::ms),
        [1000, 1200, 1600, 1400]
    );
    assert_eq!(
        (Anim::Blink.opacity(0.49), Anim::Blink.opacity(0.5)),
        (1.0, 0.0)
    );
    assert!(
        near(Anim::Wave.opacity(0.0), 0.25)
            && near(Anim::Wave.opacity(0.35), 1.0)
            && near(Anim::Wave.opacity(0.99), 0.25)
    );
    assert!(
        near(Anim::Fill.opacity(0.05), 0.18)
            && near(Anim::Fill.opacity(0.5), 1.0)
            && near(Anim::Fill.opacity(0.95), 0.18)
    );
    assert!(
        near(Anim::Fill.opacity(0.14), 0.59),
        "fill is linear between keyframes"
    );
    assert!(near(Anim::Pulse.opacity(0.0), 1.0) && near(Anim::Pulse.opacity(0.5), 0.35));
    assert_eq!(Anim::None.opacity(0.3), 1.0);
}

/// The lit cells of a frame at `t_ms`, in reading order.
fn frame_at(state: LedState, t_ms: u64, reduce: bool) -> Vec<Cell> {
    led_frame(state, t_ms, reduce, &DARK)
        .iter()
        .flatten()
        .copied()
        .filter(|c| c.lit)
        .collect()
}

fn opacities(state: LedState, t_ms: u64) -> Vec<f32> {
    frame_at(state, t_ms, false)
        .iter()
        .map(|c| c.opacity)
        .collect()
}

#[test]
fn led_frame_is_the_grid_in_rows_of_columns() {
    let frame = led_frame(LedState::Done, 0, false, &DARK);
    assert_eq!(
        (frame.len(), frame[0].len()),
        (ROWS as usize, COLS as usize)
    );
    let flat: Vec<Cell> = frame.iter().flatten().copied().collect();
    assert_eq!(flat, cells(LedState::Done, &DARK));
}

#[test]
fn led_frame_idle_blinks_the_three_cursor_cells_every_second() {
    for (t, on) in [(0, 1.0), (499, 1.0), (500, 0.0), (999, 0.0), (1000, 1.0)] {
        for c in frame_at(LedState::Idle, t, false) {
            let cursor = c.row == 8 && c.col >= 8;
            assert_eq!(c.opacity, if cursor { on } else { 1.0 }, "t={t} {c:?}");
        }
    }
}

#[test]
fn led_frame_thinking_waves_along_the_diagonal() {
    // Each cell peaks 35% into its loop, (col + row) x 70 ms after the first.
    for c in frame_at(LedState::Thinking, 420 + 70 * 5, false) {
        let k = u64::from(c.col) + u64::from(c.row);
        let t = 420 + 70 * 5;
        let want = Anim::Wave.opacity(((t + 1200 * 20 - k * 70) % 1200) as f32 / 1200.0);
        assert!((c.opacity - want).abs() < 0.01, "{c:?}");
    }
    let at = |t| {
        frame_at(LedState::Thinking, t, false)
            .into_iter()
            .find(|c| (c.col, c.row) == (0, 5))
            .unwrap()
            .opacity
    };
    assert!((at(5 * 70) - 0.25).abs() < 0.01, "starts dim");
    assert!((at(5 * 70 + 420) - 1.0).abs() < 0.01, "peaks at 35%");
    assert!((at(5 * 70 + 1200) - 0.25).abs() < 0.01, "loops in 1.2 s");
}

#[test]
fn led_frame_tool_fills_in_reading_order_every_55_ms() {
    // The k-th lit cell starts k x 55 ms late and is full from 20% of 1.6 s.
    let at = |t| opacities(LedState::Tool, t);
    let first = |t| at(t)[0];
    let tenth = |t| at(t)[9];
    assert!((first(0) - 0.18).abs() < 0.01);
    assert!((first(320) - 1.0).abs() < 0.01);
    assert!((tenth(9 * 55) - 0.18).abs() < 0.01, "the 10th starts late");
    assert!((tenth(9 * 55 + 320) - 1.0).abs() < 0.01);
    assert!((first(1600) - 0.18).abs() < 0.01, "loops in 1.6 s");
}

#[test]
fn led_frame_waiting_pulses_the_warn_colour_in_1400_ms() {
    for c in frame_at(LedState::Waiting, 0, false) {
        assert_eq!(c.color, DARK.warn);
    }
    for (t, want) in [(0, 1.0), (700, 0.35), (1400, 1.0)] {
        for o in opacities(LedState::Waiting, t) {
            assert!((o - want).abs() < 0.01, "t={t}");
        }
    }
}

#[test]
fn led_frame_done_and_error_are_static() {
    for (state, color) in [(LedState::Done, DARK.ok), (LedState::Error, DARK.fail)] {
        for t in [0, 333, 5000] {
            let lit = frame_at(state, t, false);
            assert!(!lit.is_empty());
            assert!(lit.iter().all(|c| c.opacity == 1.0 && c.color == color));
        }
    }
}

#[test]
fn led_frame_reduced_motion_shows_one_static_lit_frame() {
    for state in STATES {
        let first = frame_at(state, 0, true);
        for t in [137, 700, 4242] {
            assert_eq!(frame_at(state, t, true), first, "{state:?} t={t}");
        }
        assert!(first.iter().all(|c| c.opacity == 1.0), "{state:?}");
    }
    let warn = frame_at(LedState::Waiting, 700, true);
    assert!(warn.iter().all(|c| c.color == DARK.warn));
}
