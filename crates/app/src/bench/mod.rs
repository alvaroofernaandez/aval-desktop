//! The kept benchmark harness (#33): scenario names here, the GPUI harness in
//! `examples/bench/`.

pub mod stats;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    KeyToPaint,
    Flood,
    Launch,
    Palette500,
}

const SCENARIOS: [Scenario; 4] = [
    Scenario::KeyToPaint,
    Scenario::Flood,
    Scenario::Launch,
    Scenario::Palette500,
];

impl Scenario {
    pub fn name(self) -> &'static str {
        match self {
            Scenario::KeyToPaint => "key-to-paint",
            Scenario::Flood => "flood",
            Scenario::Launch => "launch",
            Scenario::Palette500 => "palette-500",
        }
    }
}

/// A scenario by name; the error is the message to print before exiting.
pub fn parse(name: &str) -> Result<Scenario, String> {
    match name {
        "diff-2000" => Err("diff-2000 waits for the diff view of #6".into()),
        _ => SCENARIOS
            .into_iter()
            .find(|s| s.name() == name)
            .ok_or_else(|| {
                let names: Vec<_> = SCENARIOS.iter().map(|s| s.name()).collect();
                format!("usage: bench <{}>", names.join("|"))
            }),
    }
}
