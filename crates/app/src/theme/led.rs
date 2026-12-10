//! The agent LED (design/canvas/Led.dc.html): the app icon's dot art, 11x9
//! cells, lit in the state's colour; off cells are `fg` at `.1`.

use gpui::Rgba;

use super::colors::Colors;

pub const COLS: u8 = 11;
pub const ROWS: u8 = 9;
pub const OFF_OPACITY: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedState {
    Idle,
    Thinking,
    Tool,
    Waiting,
    Done,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedSize {
    Sm,
    Md,
    Lg,
}

impl LedSize {
    /// Width and height in px.
    pub fn px(self) -> (f32, f32) {
        match self {
            LedSize::Sm => (22.0, 18.0),
            LedSize::Md => (33.0, 27.0),
            LedSize::Lg => (88.0, 72.0),
        }
    }

    /// Dot radius in cells (the board's viewBox unit).
    pub fn radius(self) -> f32 {
        match self {
            LedSize::Md => 0.367,
            LedSize::Sm | LedSize::Lg => 0.375,
        }
    }
}

/// The loop a lit cell runs; static under reduced motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anim {
    None,
    Blink,
    Wave,
    Fill,
    Pulse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub col: u8,
    pub row: u8,
    pub lit: bool,
    pub color: Rgba,
    pub opacity: f32,
    pub anim: Anim,
    pub delay_ms: u32,
}

/// The app icon's dot art (a, check, cursor), as the board crops it.
const ART: [&str; ROWS as usize] = [
    "........#..",
    "........#..",
    ".......#...",
    ".......#...",
    ".###...#...",
    "#...#.#....",
    "#...#.#....",
    "#...##.....",
    ".###.#..###",
];

/// All 99 cells in reading order.
pub fn cells(state: LedState, colors: &Colors) -> Vec<Cell> {
    let lit_color = match state {
        LedState::Idle | LedState::Thinking | LedState::Tool => colors.fg,
        LedState::Waiting => colors.warn,
        LedState::Done => colors.ok,
        LedState::Error => colors.fail,
    };
    let mut lit_index = 0;
    let mut out = Vec::with_capacity(usize::from(COLS) * usize::from(ROWS));
    for (row, line) in (0..ROWS).zip(ART) {
        for (col, ch) in (0..COLS).zip(line.bytes()) {
            let lit = ch == b'#';
            let (anim, delay_ms) = match state {
                _ if !lit => (Anim::None, 0),
                LedState::Idle if row == 8 && col >= 8 => (Anim::Blink, 0),
                LedState::Thinking => (Anim::Wave, (u32::from(col) + u32::from(row)) * 70),
                LedState::Tool => (Anim::Fill, lit_index * 55),
                LedState::Waiting => (Anim::Pulse, 0),
                _ => (Anim::None, 0),
            };
            lit_index += u32::from(lit);
            out.push(Cell {
                col,
                row,
                lit,
                color: if lit { lit_color } else { colors.fg },
                opacity: if lit { 1.0 } else { OFF_OPACITY },
                anim,
                delay_ms,
            });
        }
    }
    out
}
