//! Relay (#49): the status and the history as the page draws them, the thresholds and the
//! levels of the ladder, and the arguments of the writes. Pure.

use crate::agents::epoch;
use crate::i18n::{Locale, format_number};

/// What `relay.status` says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub enabled: bool,
    /// The context window in tokens; 0 when aval does not know it.
    pub window: u64,
    pub runtime: String,
    /// `T0` to `T4`.
    pub tier: String,
    pub source: String,
    pub err_pct: f64,
    pub repo: Option<String>,
    pub paused: bool,
    pub relays: u64,
    pub last: Option<Last>,
    /// The handoff note; none when core cannot switch it (an older core).
    pub note: Option<bool>,
}

/// The newest relay line of the status.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Last {
    pub at: String,
    pub trigger: String,
    pub action: String,
    pub tokens_before: u64,
    pub tokens_after: u64,
}

/// One line of `relay.log`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub at: String,
    pub trigger: String,
    pub action: String,
    pub tokens_before: u64,
    pub tokens_after: u64,
    pub relay_ms: Option<u64>,
    /// `(rereads, repeats)` of the first tool calls after the relay.
    pub quality: Option<(u32, u32)>,
}

/// Everything the page reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Relay {
    pub status: Status,
    /// Oldest first, as core lists them.
    pub log: Vec<Entry>,
}

/// What the header of Estado says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Active,
    Paused,
    Disabled,
}

pub fn state(status: &Status) -> State {
    match (status.enabled, status.paused) {
        (false, _) => State::Disabled,
        (true, true) => State::Paused,
        (true, false) => State::Active,
    }
}

/// `82 %`, `0,8 %`, `0,02 %`: es-ES writes a comma, en-US a point. No trailing zeros.
pub fn percent(locale: Locale, value: f64) -> String {
    let hundredths = (value * 100.).round();
    let decimals = match hundredths % 100. {
        0. => 0,
        r if r % 10. == 0. => 1,
        _ => 2,
    };
    format!("{} %", format_number(locale, hundredths / 100., decimals))
}

/// How full `tokens` leave a `window`, 0 to 100; none without a window.
pub fn fill_pct(tokens: u64, window: u64) -> Option<u32> {
    (window > 0).then(|| (tokens.saturating_mul(100) / window).min(100) as u32)
}

/// `0,8 s`: how long a relay took.
pub fn took(locale: Locale, ms: u64) -> String {
    format!("{} s", format_number(locale, ms as f64 / 1000., 1))
}

/// The `at` of a line as its local clock, `14:02`.
pub fn clock(at: &str) -> Option<String> {
    let (_, time) = at.split_once('T')?;
    let hm = time.get(..5)?;
    let (h, m) = hm.split_once(':')?;
    let digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    (digits(h) && digits(m)).then(|| hm.to_string())
}

/// The copy key of what made a relay; none for a trigger this client does not know.
pub fn reason_key(trigger: &str) -> Option<&'static str> {
    Some(match trigger {
        "boundary-commit" => "hub.relay.reason.commit",
        "boundary-plan" => "hub.relay.reason.plan",
        "auto-compact" => "hub.relay.reason.auto",
        "manual-clear" => "hub.relay.reason.manual",
        _ => return None,
    })
}

/// The rung of the ladder an action ended on; none for one that is no relay answer.
pub fn level_of(action: &str) -> Option<u8> {
    match action {
        "replace" => Some(0),
        "steer" => Some(1),
        "new_session" => Some(3),
        _ => None,
    }
}

/// The integration tier `T0` to `T4` as a number.
pub fn tier_index(tier: &str) -> Option<u8> {
    let n: u8 = tier.strip_prefix('T')?.parse().ok()?;
    (n <= 4).then_some(n)
}

/// A mark on the bar of Cuándo actúa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub at: u8,
    pub key: &'static str,
    pub tone: Tone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Warn,
    Fail,
}

const fn mark(at: u8, key: &'static str, tone: Tone) -> Mark {
    Mark { at, key, tone }
}

/// From here relay may start, and from `RELAY_AT` it always does; in percent.
pub const WARN_AT: u8 = 50;
pub const RELAY_AT: u8 = 60;

/// The board's bar: the summary is prepared early, aval warns at 50 and 80 %, relays at 60.
pub const MARKS: [Mark; 5] = [
    mark(4, "hub.relay.mark.summary", Tone::Ok),
    mark(WARN_AT, "hub.relay.mark.warn50", Tone::Warn),
    mark(RELAY_AT, "hub.relay.mark.relay", Tone::Warn),
    mark(80, "hub.relay.mark.warn80", Tone::Fail),
    mark(100, "hub.relay.mark.full", Tone::Fail),
];

/// The relays the history lists: only the four triggers that start one, newest first.
pub fn history(log: &[Entry]) -> Vec<Entry> {
    let relays = log.iter().filter(|e| reason_key(&e.trigger).is_some());
    relays.rev().cloned().collect()
}

/// How many of `log` ran on the day of `now` (unix seconds), by the clock of the newest line.
pub fn today(log: &[Entry], now: u64) -> usize {
    let Some(offset) = log.last().and_then(|e| zone_secs(&e.at)) else {
        return 0;
    };
    let day = |secs: u64| (secs as i64 + offset).div_euclid(86_400);
    let today = day(now);
    let on_it = |e: &&Entry| epoch(&e.at).is_some_and(|t| day(t) == today);
    log.iter().filter(on_it).count()
}

/// The UTC offset of an RFC 3339 time, in seconds.
fn zone_secs(at: &str) -> Option<i64> {
    let (_, rest) = at.split_once('T')?;
    let zone = &rest[rest.find(['Z', '+', '-'])?..];
    let (sign, body) = match zone.split_at(1) {
        ("Z", _) => return Some(0),
        ("-", b) => (-1, b),
        (_, b) => (1, b),
    };
    let (h, m) = body.split_once(':')?;
    Some(sign * (h.parse::<i64>().ok()? * 3600 + m.parse::<i64>().ok()? * 60))
}

/// The agent's name as a person writes it; a runtime this client does not know shows as it came.
pub fn runtime_name(runtime: &str) -> String {
    match runtime {
        "claude-code" => "Claude Code",
        "codex" => "Codex",
        other => other,
    }
    .to_string()
}

/// `path` with the `home` folder written `~`.
pub fn tilde(path: &str, home: &str) -> String {
    match path.strip_prefix(home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            format!("~{rest}")
        }
        _ => path.to_string(),
    }
}

/// The arguments of a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Write {
    Pause,
    Resume,
    Enable,
}

/// The one write the Estado header offers in each state.
pub fn next_write(state: State) -> Write {
    match state {
        State::Active => Write::Pause,
        State::Paused => Write::Resume,
        State::Disabled => Write::Enable,
    }
}

pub fn write_args(write: Write) -> Vec<String> {
    let word = match write {
        Write::Pause => "pause",
        Write::Resume => "resume",
        Write::Enable => "enable",
    };
    vec!["relay".into(), word.into()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(at: &str, trigger: &str) -> Entry {
        Entry {
            at: at.into(),
            trigger: trigger.into(),
            ..Entry::default()
        }
    }

    #[test]
    fn the_state_is_off_before_paused_before_active() {
        let on = Status {
            enabled: true,
            ..Status::default()
        };
        assert_eq!(state(&on), State::Active);
        assert_eq!(
            state(&Status {
                paused: true,
                ..on.clone()
            }),
            State::Paused
        );
        assert_eq!(
            state(&Status {
                paused: true,
                enabled: false,
                ..on
            }),
            State::Disabled
        );
    }

    #[test]
    fn percent_follows_the_locale_and_drops_trailing_zeros() {
        assert_eq!(percent(Locale::EsEs, 82.0), "82 %");
        assert_eq!(percent(Locale::EsEs, 0.8), "0,8 %");
        assert_eq!(percent(Locale::EsEs, 0.02), "0,02 %");
        assert_eq!(percent(Locale::EnUs, 0.8), "0.8 %");
        assert_eq!(percent(Locale::EsEs, 0.0), "0 %");
        assert_eq!(percent(Locale::EsEs, 0.499), "0,5 %");
    }

    #[test]
    fn a_fill_is_a_share_of_the_window_clamped_to_a_whole() {
        assert_eq!(fill_pct(91_000, 100_000), Some(91));
        assert_eq!(fill_pct(5_000, 100_000), Some(5));
        assert_eq!(fill_pct(150_000, 100_000), Some(100));
        assert_eq!(fill_pct(5, 0), None);
    }

    #[test]
    fn a_duration_reads_in_seconds_with_one_decimal() {
        assert_eq!(took(Locale::EsEs, 800), "0,8 s");
        assert_eq!(took(Locale::EsEs, 3400), "3,4 s");
        assert_eq!(took(Locale::EnUs, 1100), "1.1 s");
    }

    #[test]
    fn the_clock_is_the_one_the_line_was_written_with() {
        assert_eq!(
            clock("2026-12-18T14:02:09.5+01:00").as_deref(),
            Some("14:02")
        );
        assert_eq!(clock("2026-12-18T09:12:00Z").as_deref(), Some("09:12"));
        assert_eq!(clock("soon"), None);
    }

    #[test]
    fn the_four_triggers_have_a_reason_and_others_none() {
        assert_eq!(
            reason_key("boundary-commit"),
            Some("hub.relay.reason.commit")
        );
        assert_eq!(reason_key("boundary-plan"), Some("hub.relay.reason.plan"));
        assert_eq!(reason_key("auto-compact"), Some("hub.relay.reason.auto"));
        assert_eq!(reason_key("manual-clear"), Some("hub.relay.reason.manual"));
        assert_eq!(reason_key("measure"), None);
    }

    #[test]
    fn an_answer_maps_to_its_rung_and_a_tier_to_its_number() {
        assert_eq!(level_of("replace"), Some(0));
        assert_eq!(level_of("steer"), Some(1));
        assert_eq!(level_of("new_session"), Some(3));
        assert_eq!(level_of("none (window 233k)"), None);
        assert_eq!(tier_index("T0"), Some(0));
        assert_eq!(tier_index("T4"), Some(4));
        assert_eq!(tier_index("T?"), None);
        assert_eq!(tier_index("T9"), None);
    }

    #[test]
    fn the_bar_marks_the_thresholds_the_board_names() {
        let at: Vec<u8> = MARKS.iter().map(|m| m.at).collect();
        assert_eq!(at, [4, 50, 60, 80, 100]);
        assert_eq!(MARKS[1].tone, Tone::Warn);
        assert_eq!(MARKS[3].key, "hub.relay.mark.warn80");
    }

    #[test]
    fn the_history_keeps_the_relays_newest_first() {
        let log = [
            entry("2026-12-18T09:12:00+01:00", "boundary-plan"),
            entry("2026-12-18T09:30:00+01:00", "measure"),
            entry("2026-12-18T10:05:00+01:00", "boundary-commit"),
            entry("2026-12-18T10:06:00+01:00", "note"),
        ];
        let rows = history(&log);
        let ats: Vec<&str> = rows.iter().map(|e| e.at.as_str()).collect();
        assert_eq!(
            ats,
            ["2026-12-18T10:05:00+01:00", "2026-12-18T09:12:00+01:00"]
        );
    }

    #[test]
    fn today_counts_the_lines_of_the_day_by_the_local_clock() {
        let log = [
            entry("2026-12-17T23:50:00+01:00", "auto-compact"),
            entry("2026-12-18T00:10:00+01:00", "auto-compact"),
            entry("2026-12-18T14:02:00+01:00", "boundary-commit"),
        ];
        // 2026-12-18 15:00 at +01:00.
        let now = epoch("2026-12-18T15:00:00+01:00").unwrap();
        assert_eq!(today(&log, now), 2);
        assert_eq!(today(&[], now), 0);
    }

    #[test]
    fn a_runtime_and_a_project_read_the_way_people_write_them() {
        assert_eq!(runtime_name("claude-code"), "Claude Code");
        assert_eq!(runtime_name("codex"), "Codex");
        assert_eq!(runtime_name("zed"), "zed");
        assert_eq!(tilde("/h/code/aval", "/h"), "~/code/aval");
        assert_eq!(tilde("/h", "/h"), "~");
        assert_eq!(tilde("/hx/code", "/h"), "/hx/code");
        assert_eq!(tilde("/h/code", ""), "/h/code");
    }

    #[test]
    fn the_writes_are_the_relay_subcommands() {
        assert_eq!(write_args(Write::Pause), ["relay", "pause"]);
        assert_eq!(write_args(Write::Resume), ["relay", "resume"]);
        assert_eq!(write_args(Write::Enable), ["relay", "enable"]);
    }

    #[test]
    fn each_state_offers_the_write_that_leaves_it() {
        assert_eq!(next_write(State::Active), Write::Pause);
        assert_eq!(next_write(State::Paused), Write::Resume);
        assert_eq!(next_write(State::Disabled), Write::Enable);
    }
}
