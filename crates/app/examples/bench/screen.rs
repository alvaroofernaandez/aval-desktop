//! One terminal's emulator state, fed with core's `terminal.output` bytes.

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::Processor;

#[derive(Clone, Copy)]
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

    /// Starts from a clean state, as after `subscribe` or `terminal.resync` (contract section 9).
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
                Some(i) => {
                    // Start after a newline, or at an escape: both begin a clean state.
                    bytes = &bytes[i + usize::from(bytes[i] == b'\n')..];
                    self.skip_lead_in = false;
                }
                None => return,
            }
        }
        self.parser.advance(&mut self.term, bytes);
    }

    pub fn resize(&mut self, size: Size) {
        self.term.resize(size);
    }

    /// The visible text of one screen row, trailing blanks trimmed.
    #[cfg(test)]
    pub fn row_text(&self, row: usize) -> String {
        use alacritty_terminal::index::{Column, Line};
        let grid = self.term.grid();
        let line = &grid[Line(row as i32)];
        let text: String = (0..grid.columns()).map(|c| line[Column(c)].c).collect();
        text.trim_end().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Screen {
        Screen::new(Size { cols: 20, rows: 4 })
    }

    #[test]
    fn chunk_ending_inside_escape_leaves_grid_unchanged() {
        let mut s = screen();
        s.reset(0);
        s.feed(b"ab\x1b[3");
        assert_eq!(s.row_text(0), "ab");
        s.feed(b"1mc");
        assert_eq!(s.row_text(0), "abc");
    }

    #[test]
    fn replay_cut_mid_escape_drops_the_lead_in() {
        let mut s = screen();
        s.reset(4096);
        s.feed(b"1;31mjunk\r\nhello");
        assert_eq!(s.row_text(0), "hello");
    }

    #[test]
    fn lead_in_spanning_chunks_is_dropped_until_newline() {
        let mut s = screen();
        s.reset(10);
        s.feed(b"\xa9tail of a cut");
        s.feed(b" line\r\nok");
        assert_eq!(s.row_text(0), "ok");
    }

    #[test]
    fn lead_in_ends_at_the_next_escape() {
        let mut s = screen();
        s.reset(10);
        s.feed(b"31mjunk\x1b[1mbold");
        assert_eq!(s.row_text(0), "bold");
    }

    #[test]
    fn stream_from_byte_zero_keeps_everything() {
        let mut s = screen();
        s.reset(0);
        s.feed(b"hi");
        assert_eq!(s.row_text(0), "hi");
    }
}
