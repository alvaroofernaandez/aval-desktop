//! The "Fijados" bar and the file that keeps its pins (#16).

pub mod diagram;

use std::collections::HashMap;

pub mod bar;
pub mod store;

/// The pins of the window, and the repo root of each open terminal.
pub struct PinsState {
    pub held: store::Held,
    /// Terminal id to the root of the repo it runs in.
    pub roots: HashMap<String, String>,
}

impl Default for PinsState {
    fn default() -> Self {
        PinsState {
            held: store::Held::open(None),
            roots: HashMap::new(),
        }
    }
}
