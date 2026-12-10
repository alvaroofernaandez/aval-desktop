//! One terminal's emulator state, fed with core's `terminal.output` bytes.

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::Processor;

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
