//! Percentiles and the fixed JSON report of `docs/bench.md`.

use std::time::Instant;

use serde::Serialize;
use serde_json::Value;

/// A frame gap above two 60 Hz frames counts as a dropped frame.
pub const DROP_MS: f64 = 2.0 * 1000.0 / 60.0;

/// Nearest-rank percentile of `xs`, `p` in 0..=100. `None` when empty.
pub fn percentile(xs: &[f64], p: f64) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    let mut v = xs.to_vec();
    v.sort_by(f64::total_cmp);
    let rank = ((p / 100.0) * v.len() as f64).ceil().max(1.0) as usize;
    Some(v[rank.min(v.len()) - 1])
}

/// The CPU time `ps -o time=` prints, `[[d-]h:]m:ss.ss`, in seconds.
pub fn cpu_seconds(ps: &str) -> Option<f64> {
    let ps = ps.trim();
    let (days, clock) = match ps.split_once('-') {
        Some((d, rest)) => (d.parse::<f64>().ok()?, rest),
        None => (0.0, ps),
    };
    let mut total = 0.0;
    for part in clock.split(':') {
        total = total * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(days * 86400.0 + total)
}

/// Percent of one core used between two CPU readings `elapsed` seconds apart.
pub fn cpu_percent(before: f64, after: f64, elapsed: f64) -> Option<f64> {
    (elapsed > 0.0).then(|| (after - before) / elapsed * 100.0)
}

pub fn mean(xs: &[f64]) -> Option<f64> {
    (!xs.is_empty()).then(|| xs.iter().sum::<f64>() / xs.len() as f64)
}

/// Gaps between consecutive frames, in ms, and how many exceed `DROP_MS`.
pub fn frame_gaps(at: &[Instant]) -> (Vec<f64>, usize) {
    let gaps: Vec<f64> = at
        .windows(2)
        .map(|w| (w[1] - w[0]).as_secs_f64() * 1000.0)
        .collect();
    let dropped = gaps.iter().filter(|g| **g > DROP_MS).count();
    (gaps, dropped)
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub scenario: String,
    pub commit: String,
    pub date: String,
    pub machine: String,
    pub unit: String,
    pub samples: usize,
    pub p50: Option<f64>,
    pub p95: Option<f64>,
    pub p99: Option<f64>,
    pub max: Option<f64>,
    pub extra: Value,
}

impl Report {
    pub fn new(scenario: &str, unit: &str, samples: &[f64]) -> Self {
        Report {
            scenario: scenario.into(),
            commit: String::new(),
            date: String::new(),
            machine: String::new(),
            unit: unit.into(),
            samples: samples.len(),
            p50: percentile(samples, 50.0),
            p95: percentile(samples, 95.0),
            p99: percentile(samples, 99.0),
            max: percentile(samples, 100.0),
            extra: Value::Null,
        }
    }

    pub fn with_meta(self, commit: &str, date: &str, machine: &str) -> Self {
        Report {
            commit: commit.into(),
            date: date.into(),
            machine: machine.into(),
            ..self
        }
    }

    pub fn with_extra(self, extra: Value) -> Self {
        Report { extra, ..self }
    }
}
