//! One terminal's emulator state, fed with core's `terminal.output` bytes.

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::Processor;
use aval_desktop_core::terminal::select::{Cell, Line as RowLine, Lines};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub cols: usize,
    pub rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

pub struct Screen {
    pub term: Term<VoidListener>,
    parser: Processor,
    /// True until the first newline or escape of a stream that did not start at byte 0.
    skip_lead_in: bool,
}

impl Screen {
    pub fn new(size: Size) -> Self {
        Screen {
            term: Term::new(Config::default(), &size, VoidListener),
            parser: Processor::new(),
            skip_lead_in: false,
        }
    }

    /// Starts from a clean state, as after `subscribe` or `terminal.resync`
    /// (contract section 9). `seq` is the offset of the bytes that follow.
    pub fn reset(&mut self, seq: u64) {
        let size = Size {
            cols: self.term.columns(),
            rows: self.term.screen_lines(),
        };
        *self = Screen::new(size);
        // A replay that starts past byte 0 may start inside a sequence or a character.
        self.skip_lead_in = seq > 0;
    }

    pub fn feed(&mut self, mut bytes: &[u8]) {
        if self.skip_lead_in {
            match bytes.iter().position(|&b| b == b'\n' || b == 0x1b) {
                // Start after a newline, or at an escape: both begin a clean state.
                Some(i) => {
                    bytes = &bytes[i + usize::from(bytes[i] == b'\n')..];
                    self.skip_lead_in = false;
                }
                None => return,
            }
        }
        self.parser.advance(&mut self.term, bytes);
    }

    /// DECCKM: arrows send `ESC O x` instead of `ESC [ x`.
    pub fn app_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    /// Mode 2004: the program wants a paste wrapped in `ESC[200~` and `ESC[201~`.
    pub fn bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }

    /// Lines kept above the screen.
    pub fn history_size(&self) -> usize {
        self.term.grid().history_size()
    }

    /// Lines the view is scrolled back from the bottom; 0 follows the output.
    pub fn display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    /// Scrolls the view `delta` lines back (positive) or forward.
    pub fn scroll(&mut self, delta: i32) {
        self.term.scroll_display(Scroll::Delta(delta));
    }

    /// Scrolls so that line `idx` of `lines()` shows, if it is out of view.
    pub fn reveal(&mut self, idx: usize) {
        let history = self.term.grid().history_size() as i64;
        let rows = self.term.screen_lines() as i64;
        let offset = self.display_offset() as i64;
        // The top visible line is `history - offset`.
        let top = history - offset;
        let idx = idx as i64;
        if idx < top {
            self.scroll((top - idx) as i32);
        } else if idx >= top + rows {
            self.scroll(-((idx - (top + rows) + 1) as i32));
        }
    }

    /// The history and the screen as lines, oldest first.
    pub fn lines(&self) -> ScreenLines<'_> {
        ScreenLines(self)
    }

    pub fn resize(&mut self, size: Size) {
        self.term.resize(size);
    }

    /// The visible text of one screen row, trailing blanks trimmed.
    pub fn row_text(&self, row: usize) -> String {
        let grid = self.term.grid();
        let line = &grid[Line(row as i32)];
        let text: String = (0..grid.columns()).map(|c| line[Column(c)].c).collect();
        text.trim_end().to_owned()
    }
}

/// A screen as the line model of `core::terminal`.
pub struct ScreenLines<'a>(&'a Screen);

impl Lines for ScreenLines<'_> {
    fn len(&self) -> usize {
        let grid = self.0.term.grid();
        grid.history_size() + grid.screen_lines()
    }

    fn line(&self, idx: usize) -> Option<RowLine> {
        if idx >= self.len() {
            return None;
        }
        let grid = self.0.term.grid();
        let row = &grid[Line(idx as i32 - grid.history_size() as i32)];
        let cells: Vec<Cell> = (0..grid.columns())
            .map(|c| {
                let cell = &row[Column(c)];
                let spacer = cell
                    .flags
                    .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER);
                Cell {
                    ch: if spacer { ' ' } else { cell.c },
                    spacer,
                }
            })
            .collect();
        let wrapped = cells
            .len()
            .checked_sub(1)
            .is_some_and(|last| row[Column(last)].flags.contains(Flags::WRAPLINE));
        Some(RowLine { cells, wrapped })
    }
}
