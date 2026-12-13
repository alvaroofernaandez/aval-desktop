//! Numbers, costs, dates and relative times, written for a locale. The locale is an argument and
//! no clock is read: the caller passes `now` (#22).

use std::sync::atomic::{AtomicBool, Ordering};

use crate::settings::{AppLanguage, Formats};

/// How numbers and dates are written. Only two exist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Locale {
    #[default]
    EsEs,
    EnUs,
}

impl Locale {
    /// An OS locale tag (`en-GB`, `en_US.UTF-8`): any `en*` is `en-US`, everything else
    /// (or none) is `es-ES`.
    pub fn from_os(tag: Option<&str>) -> Locale {
        let english = tag.is_some_and(|t| {
            let lang = t.split(['-', '_', '.']).next().unwrap_or("");
            lang.eq_ignore_ascii_case("en")
        });
        if english { Locale::EnUs } else { Locale::EsEs }
    }
}

/// The locale `language.formats` asks for. `os` is the OS locale tag, read once at start.
pub fn locale_for(formats: Formats, app: AppLanguage, os: Option<&str>) -> Locale {
    match formats {
        Formats::System => Locale::from_os(os),
        Formats::EsEs => Locale::EsEs,
        Formats::EnUs => Locale::EnUs,
        Formats::App => match app {
            AppLanguage::Es => Locale::EsEs,
            AppLanguage::En => Locale::EnUs,
        },
    }
}

/// `value` with `decimals` places. en-US writes `1,234.5`; es-ES writes `1.234,5` and, as
/// Spanish does, groups only from five integer digits.
pub fn format_number(locale: Locale, value: f64, decimals: usize) -> String {
    let fixed = format!("{:.decimals$}", value.abs());
    let (whole, fraction) = fixed.split_once('.').unwrap_or((&fixed, ""));
    let (group, point, min_group) = match locale {
        Locale::EnUs => (',', '.', 4),
        Locale::EsEs => ('.', ',', 5),
    };
    let mut grouped = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if whole.len() >= min_group && i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(group);
        }
        grouped.push(digit);
    }
    let negative = value < 0.0 && fixed.chars().any(|c| c.is_ascii_digit() && c != '0');
    let sign = if negative { "-" } else { "" };
    if fraction.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}{point}{fraction}")
    }
}

/// A cost in dollars: `$0.42` in en-US, `0,42 $` in es-ES.
pub fn format_cost(locale: Locale, dollars: f64) -> String {
    let n = format_number(locale, dollars, 2);
    match locale {
        Locale::EnUs => format!("${n}"),
        Locale::EsEs => format!("{n} $"),
    }
}

/// How long ago `then` was at `now`, both in unix seconds: `hace 2 min` or `2 min ago`.
/// Under a minute, or in the future, it is `ahora` or `now`.
pub fn format_relative(locale: Locale, now: i64, then: i64) -> String {
    let secs = now.saturating_sub(then);
    let (n, unit) = match secs {
        ..60 => {
            return match locale {
                Locale::EsEs => "ahora",
                Locale::EnUs => "now",
            }
            .to_string();
        }
        60..3600 => (secs / 60, "min"),
        3600..86_400 => (secs / 3600, "h"),
        _ => (secs / 86_400, "d"),
    };
    match locale {
        Locale::EsEs => format!("hace {n} {unit}"),
        Locale::EnUs => format!("{n} {unit} ago"),
    }
}

const MONTHS_ES: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];
const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The short date of unix second `at` with the local `utc_offset` in seconds: `2 dic`, `Dec 2`.
pub fn format_date(locale: Locale, at: i64, utc_offset: i32) -> String {
    let days = (at + i64::from(utc_offset)).div_euclid(86_400);
    let (month, day) = civil_month_day(days);
    match locale {
        Locale::EsEs => format!("{day} {}", MONTHS_ES[month - 1]),
        Locale::EnUs => format!("{} {day}", MONTHS_EN[month - 1]),
    }
}

/// Month (1-12) and day of the civil date `days` after 1970-01-01 (Hinnant's algorithm).
fn civil_month_day(days: i64) -> (usize, i64) {
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (month as usize, day)
}

static ENGLISH_FORMATS: AtomicBool = AtomicBool::new(false);

/// Sets the locale the app writes numbers and dates in.
pub fn set_active_locale(locale: Locale) {
    ENGLISH_FORMATS.store(locale == Locale::EnUs, Ordering::Relaxed);
}

/// The locale the app writes numbers and dates in.
pub fn active_locale() -> Locale {
    if ENGLISH_FORMATS.load(Ordering::Relaxed) {
        Locale::EnUs
    } else {
        Locale::EsEs
    }
}
