//! A screen as rows of runs, backgrounds and a cursor: the data the view paints.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use gpui::Rgba;

use super::screen::Screen;
use crate::theme::ansi::{Resolver, TermColor};

/// A stretch of one colour and weight; `len` counts bytes of `Row::text`.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub len: usize,
    pub fg: Rgba,
    pub bold: bool,
}

/// A background span over `cols` columns from `col`.
#[derive(Clone, Debug, PartialEq)]
pub struct Bg {
    pub col: usize,
    pub cols: usize,
    pub color: Rgba,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub text: String,
    pub runs: Vec<Run>,
    pub bgs: Vec<Bg>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub col: usize,
    pub row: usize,
}

/// One `Row` per screen row, colours resolved through `resolver`.
pub fn rows(screen: &Screen, resolver: &Resolver) -> Vec<Row> {
    let grid = screen.term.grid();
    let default_bg = resolver.resolve(TermColor::Background);
    // Scrolled back, row 0 is a line of the history.
    let offset = grid.display_offset() as i32;
    (0..grid.screen_lines())
        .map(|r| {
            let line = &grid[Line(r as i32 - offset)];
            let mut row = Row {
                text: String::with_capacity(grid.columns()),
                runs: Vec::new(),
                bgs: Vec::new(),
            };
            for c in 0..grid.columns() {
                let cell = &line[Column(c)];
                let (mut fg, mut bg) = (
                    resolver.resolve(term_color(cell.fg)),
                    resolver.resolve(term_color(cell.bg)),
                );
                if cell.flags.contains(Flags::INVERSE) {
                    std::mem::swap(&mut fg, &mut bg);
                }
                let ch = if cell
                    .flags
                    .intersects(Flags::WIDE_CHAR_SPACER | Flags::HIDDEN)
                {
                    ' '
                } else {
                    cell.c
                };
                let bold = cell.flags.contains(Flags::BOLD);
                row.text.push(ch);
                match row.runs.last_mut() {
                    Some(run) if run.fg == fg && run.bold == bold => run.len += ch.len_utf8(),
                    _ => row.runs.push(Run {
                        len: ch.len_utf8(),
                        fg,
                        bold,
                    }),
                }
                if bg != default_bg {
                    match row.bgs.last_mut() {
                        Some(b) if b.color == bg && b.col + b.cols == c => b.cols += 1,
                        _ => row.bgs.push(Bg {
                            col: c,
                            cols: 1,
                            color: bg,
                        }),
                    }
                }
            }
            row
        })
        .collect()
}

/// The cursor cell; `None` when the program hid it or the view is scrolled back.
pub fn cursor(screen: &Screen) -> Option<Cursor> {
    let term = &screen.term;
    let grid = term.grid();
    if grid.display_offset() != 0 || !term.mode().contains(TermMode::SHOW_CURSOR) {
        return None;
    }
    let p = grid.cursor.point;
    Some(Cursor {
        col: p.column.0,
        row: usize::try_from(p.line.0).ok()?,
    })
}

fn term_color(c: Color) -> TermColor {
    match c {
        Color::Spec(rgb) => TermColor::Rgb(rgb.r, rgb.g, rgb.b),
        Color::Indexed(i) => TermColor::Indexed(i),
        Color::Named(n) => match n {
            NamedColor::Background => TermColor::Background,
            NamedColor::Cursor => TermColor::Cursor,
            // Dim colours draw as their normal hue; the palette has one `dim` grey.
            n if (n as usize) < 16 => TermColor::Indexed(n as u8),
            n if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize)
                .contains(&(n as usize)) =>
            {
                TermColor::Indexed((n as usize - NamedColor::DimBlack as usize) as u8)
            }
            _ => TermColor::Foreground,
        },
    }
}
