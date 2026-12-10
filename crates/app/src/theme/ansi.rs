//! Terminal colours resolved from the active palette. The terminal view builds
//! one `Resolver` per frame and resolves every cell through it.

use std::cell::Cell;

use gpui::Rgba;

use super::Palette;

/// A cell colour as the terminal reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TermColor {
    /// 0-15 are the named colours, 16-231 the xterm cube, 232-255 the greys.
    Indexed(u8),
    Rgb(u8, u8, u8),
    Foreground,
    Background,
    Cursor,
}

thread_local! {
    static BUILDS: Cell<usize> = const { Cell::new(0) };
}

/// Resolvers built on this thread, so a test can prove one build per frame.
pub fn builds() -> usize {
    BUILDS.with(Cell::get)
}

pub struct Resolver {
    table: [Rgba; 256],
    fg: Rgba,
    bg: Rgba,
    cursor: Rgba,
}

/// Steps of each channel in the xterm 6x6x6 cube.
const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];

fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: 1.0,
    }
}

impl Resolver {
    pub fn new(palette: &Palette) -> Self {
        BUILDS.with(|b| b.set(b.get() + 1));
        let (c, a) = (palette.colors, palette.ansi);
        // Owner-approved mapping (odd/tasks/theme.md): tokens.json has 10 ANSI colours, not 16.
        let named = [
            c.win, a.red, a.green, a.yellow, a.blue, a.violet, a.cyan, c.fg, //
            a.dim, a.red, a.green, a.yellow, a.blue, a.pink, a.cyan, c.fg,
        ];
        let table = std::array::from_fn(|i| match i {
            0..16 => named[i],
            16..232 => {
                let n = i - 16;
                rgb(CUBE[n / 36], CUBE[n / 6 % 6], CUBE[n % 6])
            }
            _ => {
                let v = 8 + 10 * (i - 232) as u8;
                rgb(v, v, v)
            }
        });
        Resolver {
            table,
            fg: a.fg,
            bg: c.panel,
            cursor: a.cur,
        }
    }

    pub fn resolve(&self, color: TermColor) -> Rgba {
        match color {
            TermColor::Indexed(i) => self.table[usize::from(i)],
            TermColor::Rgb(r, g, b) => rgb(r, g, b),
            TermColor::Foreground => self.fg,
            TermColor::Background => self.bg,
            TermColor::Cursor => self.cursor,
        }
    }
}
