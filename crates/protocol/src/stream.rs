//! The seq contract and the resync rule of one terminal's output
//! (docs/core-contract.md section 9).

/// What to do with a `terminal.output`.
#[derive(Debug, PartialEq, Eq)]
pub enum Apply<'a> {
    /// Reset the emulator, then feed these bytes. They can start in the
    /// middle of an escape sequence; the emulator drops that lead-in.
    Reset(&'a [u8]),
    Feed(&'a [u8]),
    /// Every byte was already applied.
    Skip,
}

/// Tracks the next expected offset of one terminal's stream.
#[derive(Debug, Default)]
pub struct TerminalStream {
    /// `None` until the first output, and again after a resync or a gap.
    next: Option<u64>,
}

impl TerminalStream {
    pub fn output<'a>(&mut self, seq: u64, data: &'a [u8]) -> Apply<'a> {
        let end = seq + data.len() as u64;
        match self.next {
            Some(next) if seq <= next => {
                self.next = Some(end.max(next));
                match data.get((next - seq) as usize..) {
                    Some(rest) if !rest.is_empty() => Apply::Feed(rest),
                    _ => Apply::Skip,
                }
            }
            // A first output, or a seq past the next one: bytes were lost.
            _ => {
                self.next = Some(end);
                Apply::Reset(data)
            }
        }
    }

    /// On `terminal.resync`, and on `terminal.gap`, which this client treats
    /// the same way.
    pub fn resync(&mut self) {
        self.next = None;
    }
}
