//! The dot field (design/canvas/Motion.dc.html, `av-sweep`): dots on an 8 px
//! pitch at `.08`, and a soft light that rises through them in 4 s. The LED
//! grid is 11 x 9 and so is the field the Led, Onboarding and Water boards
//! share. The sweep is never drawn behind text, and is off when idle or reduced.

use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, px};

use super::colors::Colors;
use super::motion::{Clock, MOTION, Prefs};

pub const COLS: u8 = 11;
pub const ROWS: u8 = 9;
/// Distance between two dots, in px.
pub const PITCH: f32 = 8.0;
/// A dot's own diameter, in px (the board's 1 px radius, softened to 1.6).
const DOT: f32 = 2.6;
pub const BASE_ALPHA: f32 = 0.08;
/// The light is a band this tall, as a fraction of the field.
const BAND: f32 = 0.4;
/// The band's top edge travels from `START` to `END` of the field height:
/// `background-position` 120 % to -120 % of the free `1 - BAND`.
const START: f32 = 1.2 * (1.0 - BAND);
const END: f32 = -START;
/// Peak alpha of the light over a white dot (dark theme) and a black one.
const PEAK_DARK: f32 = 0.55;
const PEAK_LIGHT: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sweep {
    On,
    Off,
}

/// Centre of `row`, 0 at the top of the field and 1 at the bottom.
pub fn row_y(row: u8) -> f32 {
    (f32::from(row) + 0.5) / f32::from(ROWS)
}

/// How much of the light reaches height `y` at `t_ms`, 0 to 1. The board's
/// animation is `linear`, a loop of `dotSweep`.
pub fn sweep_level(y: f32, t_ms: u64) -> f32 {
    let phase = (t_ms % MOTION.dot_sweep.ms) as f32 / MOTION.dot_sweep.ms as f32;
    let top = START + (END - START) * phase;
    let u = (y - top) / BAND;
    if !(0.0..=1.0).contains(&u) {
        return 0.0;
    }
    1.0 - (2.0 * u - 1.0).abs()
}

/// Whether the light is drawn at all.
pub fn sweep_on(reduce: bool, idle: bool, behind_text: bool) -> bool {
    !(reduce || idle || behind_text)
}

/// A dot's alpha in `row` at `t_ms`: the base dot with the light laid over it.
pub fn alpha(row: u8, t_ms: u64, colors: &Colors, sweep: Sweep) -> f32 {
    if sweep == Sweep::Off {
        return BASE_ALPHA;
    }
    let peak = if colors.fg.r > 0.5 {
        PEAK_DARK
    } else {
        PEAK_LIGHT
    };
    let light = peak * sweep_level(row_y(row), t_ms);
    1.0 - (1.0 - BASE_ALPHA) * (1.0 - light)
}

/// The field as an element. It draws the shared clock's frame only while the
/// sweep is on, so a still field costs no frames.
#[derive(IntoElement)]
pub struct DotField {
    colors: &'static Colors,
    idle: bool,
    behind_text: bool,
}

pub fn dots(colors: &'static Colors) -> DotField {
    DotField {
        colors,
        idle: false,
        behind_text: false,
    }
}

impl DotField {
    /// Nothing is happening: the field stays still.
    pub fn idle(mut self, idle: bool) -> Self {
        self.idle = idle;
        self
    }

    /// Text sits over the field: no light.
    pub fn behind_text(mut self, behind_text: bool) -> Self {
        self.behind_text = behind_text;
        self
    }
}

impl RenderOnce for DotField {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let reduce = Prefs::get(cx).reduce;
        let on = sweep_on(reduce, self.idle, self.behind_text);
        let t = if on { Clock::sample(cx) } else { None };
        let sweep = if t.is_some() { Sweep::On } else { Sweep::Off };
        let colors = self.colors;
        div()
            .relative()
            .w(px(f32::from(COLS) * PITCH))
            .h(px(f32::from(ROWS) * PITCH))
            .flex_none()
            .children((0..ROWS).flat_map(move |row| {
                let a = alpha(row, t.unwrap_or(0), colors, sweep);
                (0..COLS).map(move |col| {
                    let mut tint = colors.fg;
                    tint.a = a;
                    div()
                        .absolute()
                        .left(px((f32::from(col) + 0.5) * PITCH - DOT / 2.0))
                        .top(px((f32::from(row) + 0.5) * PITCH - DOT / 2.0))
                        .size(px(DOT))
                        .rounded_full()
                        .bg(tint)
                })
            }))
    }
}
