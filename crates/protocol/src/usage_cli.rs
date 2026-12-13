//! `aval usage` and the `usage.billing` key (#23). The 5-hour block and the
//! per-day rows come from the CLI until core has a method for them
//! (aval#416); replace this module then.

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;

use crate::aval_version::capture;

/// A real run takes about 10 s on a large history.
const TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Billing {
    Subscription,
    Api,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DayRow {
    /// `YYYY-MM-DD`.
    pub key: String,
    pub total: u64,
    pub cost_usd: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block5h {
    pub active: bool,
    pub start: String,
    pub end: String,
    pub remaining_seconds: u64,
    pub share_percent: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub billing: Billing,
    pub days: Vec<DayRow>,
    pub block: Option<Block5h>,
}

#[derive(Deserialize)]
struct Raw {
    billing: String,
    rows: Vec<RawRow>,
    block_5h: Option<RawBlock>,
}

#[derive(Deserialize)]
struct RawRow {
    key: String,
    total: u64,
    #[serde(default)]
    cost_usd: Option<f64>,
}

#[derive(Deserialize)]
struct RawBlock {
    active: bool,
    start: String,
    end: String,
    remaining_seconds: u64,
    share_percent: Option<f64>,
}

fn billing(word: &str) -> Option<Billing> {
    match word {
        "subscription" => Some(Billing::Subscription),
        "api" => Some(Billing::Api),
        _ => None,
    }
}

/// The JSON of `aval usage --window 7d --by day --json`; it carries the
/// 5-hour block too, so one run answers both.
pub fn parse_report(text: &str) -> io::Result<Report> {
    let raw: Raw = serde_json::from_str(text).map_err(io::Error::other)?;
    Ok(Report {
        billing: billing(&raw.billing).unwrap_or(Billing::Subscription),
        days: raw
            .rows
            .into_iter()
            .map(|r| DayRow {
                key: r.key,
                total: r.total,
                cost_usd: r.cost_usd,
            })
            .collect(),
        block: raw.block_5h.map(|b| Block5h {
            active: b.active,
            start: b.start,
            end: b.end,
            remaining_seconds: b.remaining_seconds,
            share_percent: b.share_percent,
        }),
    })
}

/// `usage.billing` from the lines of the aval config file; none when it is
/// absent or not a known mode (aval then defaults to `subscription`).
pub fn billing_from_config(text: &str) -> Option<Billing> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "usage.billing").then(|| billing(value.trim()))?
    })
}

/// Runs the report with `env` (the login environment); the CLI reads every
/// session file, so it takes seconds: call it off the UI thread.
pub fn read(aval: &Path, env: &HashMap<String, String>) -> io::Result<Report> {
    let args = ["usage", "--window", "7d", "--by", "day", "--json"];
    parse_report(&capture(aval, env, &args, TIMEOUT)?)
}
