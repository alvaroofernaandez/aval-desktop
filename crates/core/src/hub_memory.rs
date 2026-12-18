//! The Memoria page of the hub (#20): the type chips and what core's `type` takes for each,
//! the sub-line and date of a result, and the count line. Pure.

/// How long typing pauses before a search runs; not a setting.
pub const DEBOUNCE_MS: u64 = 250;

/// One type chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    All,
    Decision,
    Bug,
    Pattern,
    Discovery,
}

impl Chip {
    pub const ALL: [Chip; 5] = [
        Chip::All,
        Chip::Decision,
        Chip::Bug,
        Chip::Pattern,
        Chip::Discovery,
    ];

    /// The `type` of `memory.search`; none for "Todo".
    pub fn core_type(self) -> Option<&'static str> {
        match self {
            Chip::All => None,
            Chip::Decision => Some("decision"),
            Chip::Bug => Some("bug"),
            Chip::Pattern => Some("pattern"),
            Chip::Discovery => Some("discovery"),
        }
    }

    /// The copy key of the chip and of the type word in a sub-line.
    pub fn label_key(self) -> &'static str {
        match self {
            Chip::All => "hub.memory.chip.all",
            Chip::Decision => "hub.memory.chip.decision",
            Chip::Bug => "hub.memory.chip.bug",
            Chip::Pattern => "hub.memory.chip.pattern",
            Chip::Discovery => "hub.memory.chip.discovery",
        }
    }

    /// The chip of a core `type`; a type this client does not know has none.
    pub fn of_type(core_type: &str) -> Option<Chip> {
        Chip::ALL
            .into_iter()
            .find(|c| c.core_type() == Some(core_type))
    }
}

/// One entry of `memory.search`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub id: String,
    pub project: String,
    pub kind: String,
    pub title: String,
    pub content: String,
    /// RFC 3339, absent when the store does not know it.
    pub created_at: Option<String>,
}

/// `(day, month)` of an RFC 3339 time, as written in it.
pub fn day_month(created_at: &str) -> Option<(u32, u32)> {
    let mut date = created_at.split('T').next()?.split('-').skip(1);
    let month: u32 = date.next()?.parse().ok()?;
    let day: u32 = date.next()?.parse().ok()?;
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then_some((day, month))
}

/// `<type> · <project>` and ` · <date>` only when there is one.
pub fn sub_line(kind: &str, project: &str, date: Option<&str>) -> String {
    match date {
        Some(date) => format!("{kind} · {project} · {date}"),
        None => format!("{kind} · {project}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chip_maps_to_core_type() {
        let got: Vec<_> = Chip::ALL.iter().map(|c| c.core_type()).collect();
        assert_eq!(
            got,
            [
                None,
                Some("decision"),
                Some("bug"),
                Some("pattern"),
                Some("discovery")
            ]
        );
        assert_eq!(Chip::of_type("bug"), Some(Chip::Bug));
        assert_eq!(Chip::of_type("weird"), None);
    }

    #[test]
    fn the_sub_line_shows_the_date_only_when_there_is_one() {
        assert_eq!(
            sub_line("decisión", "aval", Some("7 dic")),
            "decisión · aval · 7 dic"
        );
        assert_eq!(sub_line("error", "aval", None), "error · aval");
    }

    #[test]
    fn the_day_and_month_come_from_the_rfc_3339_time() {
        assert_eq!(day_month("2026-12-07T10:00:00Z"), Some((7, 12)));
        assert_eq!(day_month("2026-13-07T10:00:00Z"), None);
        assert_eq!(day_month("soon"), None);
    }
}
