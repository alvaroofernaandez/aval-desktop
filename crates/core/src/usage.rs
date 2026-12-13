//! The usage overlay (#23): what each provider used in the last 7 days, the
//! weekly limit and where it comes from, per billing mode. Pure: the clock
//! is an argument.

use crate::agents::money;
use crate::i18n::{t, t_with};

/// aval's own `usage.billing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Billing {
    Subscription,
    Api,
}

/// Who told us the share used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitSource {
    StatusLine,
    SessionFile,
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    pub name: String,
    pub spend_usd: Option<f64>,
    pub tokens: u64,
    pub share_percent: Option<f64>,
    pub source: LimitSource,
}

/// The 5-hour block of `aval usage --window 5h`.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub active: bool,
    pub remaining_seconds: u64,
    pub share_percent: Option<f64>,
}

/// One row of `aval usage --by day`; `day` is `YYYY-MM-DD`.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub day: String,
    pub tokens: u64,
    pub cost_usd: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub providers: Vec<Provider>,
    pub block: Option<Block>,
    pub days: Vec<Day>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderView {
    pub name: String,
    /// Tokens (subscription) or the estimated amount (pay per use).
    pub used: String,
    /// `62 %` or `No disponible`.
    pub limit: String,
    /// `Según Claude Code`, or the provider's reason when it has no limit.
    pub source: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub providers: Vec<ProviderView>,
    pub today: String,
    pub week: String,
    /// `(label, value)` per day; pay per use only.
    pub per_day: Vec<(String, String)>,
    pub block: Option<String>,
    pub empty: bool,
}

pub fn view(billing: Billing, snapshot: &Snapshot, today: &str) -> View {
    let api = billing == Billing::Api;
    // A day with no cost is a day with nothing priced; a provider with none
    // gives no figure at all.
    let day_amount = |usd: Option<f64>| money(usd.unwrap_or(0.0));
    let providers = snapshot.providers.iter().map(|p| ProviderView {
        name: capitalise(&p.name),
        used: match (api, p.spend_usd) {
            (false, _) => tokens(p.tokens),
            (true, Some(usd)) => money(usd),
            (true, None) => t("usage.limit.na"),
        },
        limit: p
            .share_percent
            .map(percent)
            .unwrap_or_else(|| t("usage.limit.na")),
        source: source_text(p),
    });
    let today_row = snapshot.days.iter().find(|d| d.day == today);
    let week_tokens: u64 = snapshot.providers.iter().map(|p| p.tokens).sum();
    let week_usd: f64 = snapshot.providers.iter().filter_map(|p| p.spend_usd).sum();
    let per_day = snapshot
        .days
        .iter()
        .filter(|_| api)
        .map(|d| (day_label(&d.day), day_amount(d.cost_usd)));
    View {
        providers: providers.collect(),
        today: if api {
            day_amount(today_row.and_then(|d| d.cost_usd))
        } else {
            tokens(today_row.map_or(0, |d| d.tokens))
        },
        week: if api {
            money(week_usd)
        } else {
            tokens(week_tokens)
        },
        per_day: per_day.collect(),
        block: snapshot.block.as_ref().filter(|b| b.active).map(block_line),
        empty: snapshot.providers.is_empty(),
    }
}

fn capitalise(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// `62 %`; no decimals.
fn percent(share: f64) -> String {
    t_with(
        "usage.percent",
        &[("n", &format!("{}", share.round() as i64))],
    )
}

fn source_text(p: &Provider) -> String {
    let name = capitalise(&p.name);
    match p.source {
        LimitSource::StatusLine => t("usage.source.status_line"),
        LimitSource::SessionFile => t_with("usage.source.session_file", &[("name", &name)]),
        LimitSource::None => t_with("usage.source.none", &[("name", &name)]),
    }
}

/// `900`, `12,9 mil`, `12,9 M`, `1,2 mil M`: es-ES, one decimal.
fn tokens(n: u64) -> String {
    let (value, key) = match n {
        0..1_000 => return n.to_string(),
        1_000..1_000_000 => (n as f64 / 1e3, "usage.tokens.thousand"),
        1_000_000..1_000_000_000 => (n as f64 / 1e6, "usage.tokens.million"),
        _ => (n as f64 / 1e9, "usage.tokens.billion"),
    };
    t_with(key, &[("n", &format!("{value:.1}").replace('.', ","))])
}

/// `8 dic` from `2026-12-08`; the key itself when it does not read.
fn day_label(day: &str) -> String {
    let mut parts = day.split('-').skip(1).map(|p| p.parse::<u32>());
    match (parts.next(), parts.next()) {
        (Some(Ok(m @ 1..=12)), Some(Ok(d))) => t_with(
            "usage.day",
            &[
                ("d", &d.to_string()),
                ("month", &t(&format!("usage.month.{m}"))),
            ],
        ),
        _ => day.to_string(),
    }
}

fn block_line(b: &Block) -> String {
    let share = b
        .share_percent
        .map(percent)
        .unwrap_or_else(|| t("usage.limit.na"));
    let (h, m) = (b.remaining_seconds / 3600, b.remaining_seconds % 3600 / 60);
    t_with(
        "usage.block",
        &[
            ("share", &share),
            ("h", &h.to_string()),
            ("m", &m.to_string()),
        ],
    )
}

/// The overlay asks again no sooner than this.
pub const POLL_MS: u64 = 30_000;

/// When the overlay may ask again; milliseconds from any monotonic clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct Refresh {
    last: Option<u64>,
}

impl Refresh {
    /// Nothing asked yet, or the last ask was 30 s ago.
    pub fn poll_due(&self, now: u64) -> bool {
        self.last
            .is_none_or(|last| now.saturating_sub(last) >= POLL_MS)
    }

    pub fn started(&mut self, now: u64) {
        self.last = Some(now);
    }
}
