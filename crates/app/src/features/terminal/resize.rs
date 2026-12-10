//! What to tell core about a pane's size: pure, so the rule is tested without
//! a window (docs/core-contract.md, "Size").

use aval_desktop_protocol::types::CellSize;

use super::screen::Size;

/// The cells as core takes them: 1 to 65535 each.
pub fn cells(size: Size) -> CellSize {
    let cell = |n: usize| u16::try_from(n).unwrap_or(u16::MAX).max(1);
    CellSize::new(cell(size.cols), cell(size.rows)).expect("both are at least 1")
}

/// Remembers the size core last got, since core does not store it.
#[derive(Debug, Default)]
pub struct ResizeGate {
    sent: Option<CellSize>,
}

impl ResizeGate {
    /// The size to send for a pane now `size` big, if any: when it changed, or
    /// when `resend` says core lost it (a reconnect, or `restoring` to `alive`).
    pub fn next(&mut self, size: Size, resend: bool) -> Option<CellSize> {
        let cells = cells(size);
        if !resend && self.sent == Some(cells) {
            return None;
        }
        self.sent = Some(cells);
        Some(cells)
    }
}
