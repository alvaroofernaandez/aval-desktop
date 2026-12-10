//! The kept benchmark harness (#33): scenario names here, the GPUI harness in
//! `examples/bench/`.

pub mod stats;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    KeyToPaint,
    Flood,
    Launch,
}

const SCENARIOS: [Scenario; 3] = [Scenario::KeyToPaint, Scenario::Flood, Scenario::Launch];

impl Scenario {
    pub fn name(self) -> &'static str {
        match self {
            Scenario::KeyToPaint => "key-to-paint",
            Scenario::Flood => "flood",
            Scenario::Launch => "launch",
        }
    }
}

/// A scenario by name; the error is the message to print before exiting.
pub fn parse(name: &str) -> Result<Scenario, String> {
    match name {
        "palette-500" => Err("palette-500 waits for the palette of #8".into()),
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
