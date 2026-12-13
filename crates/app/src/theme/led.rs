//! The agent LED (design/canvas/Led.dc.html): the app icon's dot art, 11x9
//! cells, lit in the state's colour; off cells are `fg` at `.1`.

use gpui::{App, IntoElement, ParentElement, RenderOnce, Rgba, Styled, Window, div, px};

use super::colors::Colors;
use super::motion::{Clock, Easing};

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

impl Anim {
    /// Loop length in ms (the board's keyframes).
    pub fn ms(self) -> u64 {
        match self {
            Anim::None => 0,
            Anim::Blink => 1000,
            Anim::Wave => 1200,
            Anim::Fill => 1600,
            Anim::Pulse => 1400,
        }
    }

    /// Opacity at phase `t` in 0..1 of the loop.
    pub fn opacity(self, t: f32) -> f32 {
        match self {
            Anim::None => 1.0,
            Anim::Blink => {
                if t < 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Anim::Wave => keyframes(t, &[(0.0, 0.25), (0.35, 1.0), (1.0, 0.25)], EASE_IN_OUT),
            Anim::Fill => keyframes(
                t,
                &[
                    (0.0, 0.18),
                    (0.08, 0.18),
                    (0.2, 1.0),
                    (0.8, 1.0),
                    (0.92, 0.18),
                    (1.0, 0.18),
                ],
                Easing::Linear,
            ),
            Anim::Pulse => keyframes(t, &[(0.0, 1.0), (0.5, 0.35), (1.0, 1.0)], EASE_IN_OUT),
        }
    }
}

const EASE_IN_OUT: Easing = Easing::CubicBezier(0.42, 0.0, 0.58, 1.0);

/// CSS keyframes: `(offset, value)` pairs, `easing` applied within each segment.
fn keyframes(t: f32, frames: &[(f32, f32)], easing: Easing) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let i = frames
        .windows(2)
        .position(|w| t <= w[1].0)
        .unwrap_or(frames.len() - 2);
    let ((t0, v0), (t1, v1)) = (frames[i], frames[i + 1]);
    v0 + (v1 - v0) * easing.apply((t - t0) / (t1 - t0))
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

/// The grid at `t_ms`, rows of columns. Each lit cell runs its loop, late by
/// its delay; with `reduce` the loops stop and the lit cells stay lit.
pub fn led_frame(
    state: LedState,
    t_ms: u64,
    reduce: bool,
    colors: &Colors,
) -> [[Cell; COLS as usize]; ROWS as usize] {
    let mut all = cells(state, colors).into_iter();
    std::array::from_fn(|_| {
        std::array::from_fn(|_| {
            let mut cell = all.next().expect("99 cells");
            if cell.lit && cell.anim != Anim::None && !reduce {
                let ms = i64::from(cell.anim.ms() as u32);
                let late = t_ms as i64 - i64::from(cell.delay_ms);
                cell.opacity = cell.anim.opacity(late.rem_euclid(ms) as f32 / ms as f32);
            }
            cell
        })
    })
}

/// The LED as an element; it draws the frame of the shared clock, so it keeps
/// the clock alive while it is on screen. Under `reduce` it draws one still frame.
pub fn led(state: LedState, size: LedSize, colors: &'static Colors, reduce: bool) -> Led {
    Led {
        state,
        size,
        colors,
        reduce,
    }
}

#[derive(IntoElement)]
pub struct Led {
    state: LedState,
    size: LedSize,
    colors: &'static Colors,
    reduce: bool,
}

impl RenderOnce for Led {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let animated = !self.reduce && !matches!(self.state, LedState::Done | LedState::Error);
        let t = if animated { Clock::sample(cx) } else { None };
        let frame = led_frame(self.state, t.unwrap_or(0), t.is_none(), self.colors);
        let (w, h) = self.size.px();
        let pitch = w / f32::from(COLS);
        let diameter = 2.0 * self.size.radius() * pitch;
        div()
            .relative()
            .w(px(w))
            .h(px(h))
            .flex_none()
            .children(frame.into_iter().flatten().map(move |c| {
                div()
                    .absolute()
                    .left(px((f32::from(c.col) + 0.5) * pitch - diameter / 2.0))
                    .top(px((f32::from(c.row) + 0.5) * pitch - diameter / 2.0))
                    .size(px(diameter))
                    .rounded_full()
                    .bg(c.color)
                    .opacity(c.opacity)
            }))
    }
}
