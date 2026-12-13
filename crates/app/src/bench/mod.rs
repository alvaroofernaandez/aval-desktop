//! The kept benchmark harness (#33): scenario names here, the GPUI harness in
//! `examples/bench/`.

pub mod stats;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    KeyToPaint,
    Flood,
    Launch,
    Palette500,
    Diff2000,
    Idle,
}

const SCENARIOS: [Scenario; 6] = [
    Scenario::KeyToPaint,
    Scenario::Flood,
    Scenario::Launch,
    Scenario::Palette500,
    Scenario::Diff2000,
    Scenario::Idle,
];

impl Scenario {
    pub fn name(self) -> &'static str {
        match self {
            Scenario::KeyToPaint => "key-to-paint",
            Scenario::Flood => "flood",
            Scenario::Launch => "launch",
            Scenario::Palette500 => "palette-500",
            Scenario::Diff2000 => "diff-2000",
            Scenario::Idle => "idle",
        }
    }
}

/// A scenario by name; the error is the message to print before exiting.
pub fn parse(name: &str) -> Result<Scenario, String> {
    SCENARIOS
        .into_iter()
        .find(|s| s.name() == name)
        .ok_or_else(|| {
            let names: Vec<_> = SCENARIOS.iter().map(|s| s.name()).collect();
            format!("usage: bench <{}>", names.join("|"))
        })
}
