//! The intro's timeline (Onboarding board, `TL`, `MARK`, `START`, `GATHER`): the app icon's
//! 24 lit cells fly in from scattered cells of a 64 x 41 grid, gather into the mark, then the
//! name is typed. Pure: the view feeds it the milliseconds since the intro began.

use crate::theme::motion::Easing;

/// The name that is typed under the mark.
pub const WORD: &str = "aval desktop";
/// When the first letter appears, in ms.
pub const TYPE_AT: u64 = 3700;
/// Between two letters, in ms.
pub const LETTER_MS: u64 = 55;
/// When the intro rests on its last frame.
pub const READY_MS: u64 = 8800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Dark,
    Cursor,
    Wake,
    Gather,
    Mark,
    Tag,
    Steps,
    Wire,
    Done,
    Ready,
}

/// Where each phase begins, in ms.
const TIMELINE: [(Phase, u64); 9] = [
    (Phase::Cursor, 300),
    (Phase::Wake, 1100),
    (Phase::Gather, 2300),
    (Phase::Mark, 3600),
    (Phase::Tag, 4500),
    (Phase::Steps, 5600),
    (Phase::Wire, 6300),
    (Phase::Done, 8100),
    (Phase::Ready, READY_MS),
];

pub fn phase(t_ms: u64) -> Phase {
    TIMELINE
        .iter()
        .rev()
        .find(|(_, at)| t_ms >= *at)
        .map_or(Phase::Dark, |(p, _)| *p)
}

/// How many letters of [`WORD`] are on screen.
pub fn typed(t_ms: u64) -> usize {
    if t_ms < TYPE_AT {
        return 0;
    }
    (((t_ms - TYPE_AT) / LETTER_MS) as usize + 1).min(WORD.len())
}

/// The app icon's lit cells on its 11 x 9 crop: the `a`, the check and the cursor.
pub const MARK: [(u8, u8); 24] = [
    (8, 0),
    (8, 1),
    (7, 2),
    (7, 3),
    (1, 4),
    (2, 4),
    (3, 4),
    (7, 4),
    (0, 5),
    (4, 5),
    (6, 5),
    (0, 6),
    (4, 6),
    (6, 6),
    (0, 7),
    (4, 7),
    (5, 7),
    (1, 8),
    (2, 8),
    (3, 8),
    (5, 8),
    (8, 8),
    (9, 8),
    (10, 8),
];

/// Scattered start cells on the 64 x 41 grid, one per mark cell.
const START: [(u8, u8); 24] = [
    (9, 18),
    (14, 12),
    (23, 13),
    (12, 2),
    (4, 33),
    (17, 23),
    (8, 24),
    (23, 3),
    (16, 35),
    (38, 30),
    (37, 4),
    (24, 38),
    (60, 21),
    (59, 3),
    (30, 33),
    (48, 17),
    (54, 9),
    (38, 36),
    (46, 34),
    (54, 25),
    (60, 10),
    (48, 5),
    (31, 20),
    (29, 5),
];

/// The delay of each cell's flight to the gathering point, in ms.
const GATHER: [u64; 24] = [
    425, 325, 50, 500, 450, 75, 350, 250, 175, 100, 200, 125, 525, 575, 25, 225, 475, 150, 300,
    400, 550, 375, 0, 275,
];

/// The first of the three cursor cells: the one that blinks alone at the start.
pub const CURSOR_CELL: usize = 22;
const FLIGHT_MS: u64 = 380;
const Y_LAG_MS: u64 = 300;
const SETTLE_MS: u64 = 820;
const SETTLE_LAG_MS: u64 = 14;
const EASE: Easing = Easing::CubicBezier(0.22, 1.0, 0.36, 1.0);

/// The grid is 64 x 41 cells of 20 px.
pub const GRID: (u8, u8) = (64, 41);
pub const CELL: f32 = 20.0;

/// Where a lit cell is, in grid cells (fractional while it flies).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
    pub lit: bool,
}

fn glide(from: f32, to: f32, t_ms: u64, start: u64, len: u64) -> f32 {
    let p = t_ms.saturating_sub(start) as f32 / len as f32;
    from + (to - from) * EASE.apply(p)
}

/// The 24 cells at `t_ms`.
pub fn dots(t_ms: u64) -> [Dot; 24] {
    let phase = phase(t_ms);
    std::array::from_fn(|k| {
        let (mx, my) = (f32::from(MARK[k].0), f32::from(MARK[k].1));
        let (sx, sy) = (f32::from(START[k].0), f32::from(START[k].1));
        let lit = match phase {
            Phase::Dark => false,
            Phase::Cursor => k == CURSOR_CELL,
            _ => true,
        };
        let gathered = (26.0 + mx, 16.0 + my);
        let (x, y) = if t_ms < TIMELINE[2].1 {
            (sx, sy)
        } else if t_ms < TIMELINE[5].1 {
            let at = TIMELINE[2].1 + GATHER[k];
            (
                glide(sx, gathered.0, t_ms, at, FLIGHT_MS),
                glide(sy, gathered.1, t_ms, at + Y_LAG_MS, FLIGHT_MS),
            )
        } else {
            let at = TIMELINE[5].1 + u64::from(MARK[k].0) * SETTLE_LAG_MS;
            (
                glide(gathered.0, 6.0 + mx, t_ms, at, SETTLE_MS),
                glide(gathered.1, 16.0 + my, t_ms, at, SETTLE_MS),
            )
        };
        Dot { x, y, lit }
    })
}

/// The frame the intro rests on, and the one drawn under reduced motion.
pub fn final_frame() -> [Dot; 24] {
    dots(READY_MS + 10_000)
}

/// Where the scene sits in a window, in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The top-left corner of the 64 x 41 grid.
    pub origin: (f32, f32),
    /// Left edge and width of the column with the tagline and the buttons.
    pub column: (f32, f32),
}

/// Where the settled mark starts on the grid and where the column starts, in cells.
const MARK_LEFT: f32 = 6.0;
const COLUMN_LEFT: f32 = 24.0;
const COLUMN_MAX: f32 = 720.0;
const MARGIN: f32 = 40.0;
/// How far a small window may crop the grid on a side, so the mark stays on screen.
const CROP: (f32, f32) = (80.0, 240.0);

/// The scene for a `w` x `h` window: the grid centred (cropped evenly, within `CROP`), and the
/// column to the right of the settled mark.
pub fn layout(w: f32, h: f32) -> Layout {
    let (gw, gh) = (f32::from(GRID.0) * CELL, f32::from(GRID.1) * CELL);
    let origin = (((w - gw) / 2.0).max(-CROP.0), ((h - gh) / 2.0).max(-CROP.1));
    let left = origin.0 + COLUMN_LEFT * CELL;
    Layout {
        origin,
        column: (left, COLUMN_MAX.min(w - left - MARGIN)),
    }
}

/// The left edge of the mark, in cells: the typed name starts under it.
pub fn mark_left(cells: &[Dot; 24]) -> f32 {
    cells.iter().map(|d| d.x).fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settled_mark_starts_where_the_layout_says() {
        assert_eq!(mark_left(&final_frame()), MARK_LEFT);
    }
}
