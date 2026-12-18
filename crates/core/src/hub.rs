//! The hub (#46): its pages, the nav groups and the action ids. Pure.

/// The action that opens the hub on Resumen.
pub const OPEN: &str = "hub.open";

/// A page of the hub; its action is `hub.open_<id>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Backups,
    Guard,
    Secrets,
    Relay,
    Notes,
    Memory,
    Skills,
    Decks,
    Release,
}

impl Page {
    pub const ALL: [Page; 10] = [
        Page::Overview,
        Page::Backups,
        Page::Guard,
        Page::Secrets,
        Page::Relay,
        Page::Notes,
        Page::Memory,
        Page::Skills,
        Page::Decks,
        Page::Release,
    ];

    /// The page of action `hub.open_<id>`.
    pub fn from_action(action: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.action() == action)
    }

    pub fn action(self) -> &'static str {
        match self {
            Page::Overview => "hub.open_overview",
            Page::Backups => "hub.open_backups",
            Page::Guard => "hub.open_guard",
            Page::Secrets => "hub.open_secrets",
            Page::Relay => "hub.open_relay",
            Page::Notes => "hub.open_notes",
            Page::Memory => "hub.open_memory",
            Page::Skills => "hub.open_skills",
            Page::Decks => "hub.open_decks",
            Page::Release => "hub.open_release",
        }
    }

    /// The copy key of the nav row and the page title.
    pub fn label_key(self) -> &'static str {
        match self {
            Page::Overview => "hub.page.overview",
            Page::Backups => "hub.page.backups",
            Page::Guard => "hub.page.guard",
            Page::Secrets => "hub.page.secrets",
            Page::Relay => "hub.page.relay",
            Page::Notes => "hub.page.notes",
            Page::Memory => "hub.page.memory",
            Page::Skills => "hub.page.skills",
            Page::Decks => "hub.page.decks",
            Page::Release => "hub.page.release",
        }
    }

    /// The copy key of the page title: the nav row's, but for Decks, whose board titles it
    /// "Planes y decks" while the row stays "Decks".
    pub fn title_key(self) -> &'static str {
        match self {
            Page::Decks => "hub.page.decks.title",
            page => page.label_key(),
        }
    }

    /// Whether the page ships; each page issue turns its row on.
    pub fn built(self) -> bool {
        matches!(
            self,
            Page::Overview
                | Page::Backups
                | Page::Guard
                | Page::Secrets
                | Page::Relay
                | Page::Notes
                | Page::Memory
                | Page::Skills
                | Page::Decks
        )
    }
}

/// A titled run of nav rows.
pub struct Group {
    pub key: &'static str,
    pub pages: &'static [Page],
}

/// The nav, top to bottom.
pub const NAV: &[Group] = &[
    Group {
        key: "hub.group.status",
        pages: &[Page::Overview, Page::Backups],
    },
    Group {
        key: "hub.group.security",
        pages: &[Page::Guard, Page::Secrets],
    },
    Group {
        key: "hub.group.context",
        pages: &[Page::Relay, Page::Notes, Page::Memory, Page::Skills],
    },
    Group {
        key: "hub.group.delivery",
        pages: &[Page::Decks, Page::Release],
    },
];

/// How one doctor check ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Warn,
    Fail,
}

/// One entry of core's `doctor.run`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub id: String,
    pub status: Status,
    pub message: String,
    pub fixable: bool,
}

impl Status {
    /// Core's word for it; one this client does not know counts as a failure
    /// rather than as healthy.
    pub fn parse(word: &str) -> Status {
        match word {
            "ok" => Status::Ok,
            "warn" => Status::Warn,
            _ => Status::Fail,
        }
    }
}

/// The checks that are fine, and those that are not.
pub fn tally(checks: &[Check]) -> (usize, usize) {
    let ok = checks.iter().filter(|c| c.status == Status::Ok).count();
    (ok, checks.len() - ok)
}

/// `(good, to fix)` for the card's summary line; none for an empty list, which has
/// nothing to summarise (core has no source to check).
pub fn summary(checks: &[Check]) -> Option<(usize, usize)> {
    (!checks.is_empty()).then(|| tally(checks))
}

/// The checks `aval doctor --fix` can repair.
pub fn fixable(checks: &[Check]) -> usize {
    checks
        .iter()
        .filter(|c| c.status != Status::Ok && c.fixable)
        .count()
}

/// How long core has run: `started` is its RFC 3339 start, `now` unix seconds. The units
/// (`d`, `h`, `min`) read the same in every language. None when `started` does not
/// read or is in the future.
pub fn uptime(started: &str, now: u64) -> Option<String> {
    let secs = now.checked_sub(crate::agents::epoch(started)?)?;
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3600, secs % 3600 / 60);
    Some(match (d, h, m) {
        (0, 0, 0) => "<1 min".to_string(),
        (0, 0, _) => format!("{m} min"),
        (0, _, _) => format!("{h} h {m} min"),
        _ => format!("{d} d {h} h"),
    })
}

/// How long ago core last checked for an update, in its largest unit (`3 d`); none when it
/// never did or `checked` does not read. A cache refreshed only by `aval install` goes
/// stale, so the card shows this.
pub fn checked_ago(checked: Option<&str>, now: u64) -> Option<String> {
    let secs = now.saturating_sub(crate::agents::epoch(checked?)?);
    Some(match secs {
        0..60 => "<1 min".to_string(),
        60..3600 => format!("{} min", secs / 60),
        3600..86_400 => format!("{} h", secs / 3600),
        _ => format!("{} d", secs / 86_400),
    })
}

/// Whether core serves `method`: `methods` is what its `hello` listed, and a core that
/// listed none (before aval#413) is tried.
pub fn serves(methods: &[String], method: &str) -> bool {
    methods.is_empty() || methods.iter().any(|m| m == method)
}

/// The hooks of each source (`user`, `project`, `local`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HookCounts {
    pub user: usize,
    pub project: usize,
    pub local: usize,
}

impl HookCounts {
    /// Counts one hook per source word; a source this client does not know is not counted.
    pub fn from_sources<'a>(sources: impl IntoIterator<Item = &'a str>) -> Self {
        let mut counts = HookCounts::default();
        for source in sources {
            match source {
                "user" => counts.user += 1,
                "project" => counts.project += 1,
                "local" => counts.local += 1,
                _ => {}
            }
        }
        counts
    }

    pub fn total(&self) -> usize {
        self.user + self.project + self.local
    }
}

/// A card while it reads, once it has read and when the read failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Load<T> {
    Loading,
    Ready(T),
    /// Why it failed, as the reader said it.
    Failed(String),
    /// Core does not serve the method this card reads: a newer one does, a retry does not.
    Unsupported,
}

/// The pages whose label holds `query` (case apart); a blank query keeps them all.
pub fn find(query: &str, label: impl Fn(Page) -> String) -> Vec<Page> {
    let query = query.trim().to_lowercase();
    Page::ALL
        .into_iter()
        .filter(|&page| label(page).to_lowercase().contains(&query))
        .collect()
}

/// The pill of a nav row: its copy key (`.one` or `.other` follows) and the count. Only what
/// the pages already read counts; nothing while it loads, failed or is zero.
pub fn badge(
    page: Page,
    doctor: &Load<Vec<Check>>,
    secrets: &Load<crate::hub_secrets::Secrets>,
    decks: &Load<Vec<crate::hub_decks::Row>>,
) -> Option<(&'static str, usize)> {
    let (key, n) = match (page, doctor, secrets, decks) {
        (Page::Overview, Load::Ready(checks), ..) => ("hub.badge.todo", tally(checks).1),
        (Page::Secrets, _, Load::Ready(s), _) => (
            "hub.badge.waits",
            s.entries
                .iter()
                .filter(|e| e.state == crate::hub_secrets::State::Pending)
                .count(),
        ),
        (Page::Decks, _, _, Load::Ready(rows)) => (
            "hub.badge.stale",
            rows.iter()
                .filter(|r| r.chip == crate::hub_decks::Chip::Stale)
                .count(),
        ),
        _ => return None,
    };
    (n > 0).then_some((key, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The board's nav: 4 groups; the issue lists 10 page ids (its "nine" is a miscount).
    #[test]
    fn decks_title_differs_from_its_nav_label() {
        assert_eq!(Page::Decks.title_key(), "hub.page.decks.title");
        assert_eq!(Page::Guard.title_key(), Page::Guard.label_key());
    }

    #[test]
    fn nav_has_four_groups_and_ten_pages() {
        assert_eq!(NAV.len(), 4);
        let pages: usize = NAV.iter().map(|g| g.pages.len()).sum();
        assert_eq!(pages, 10);
    }

    #[test]
    fn the_nav_lists_every_page_once_and_only_the_built_ones_are_on() {
        let listed: Vec<Page> = NAV.iter().flat_map(|g| g.pages.iter().copied()).collect();
        assert_eq!(listed, Page::ALL);
        let built: Vec<Page> = Page::ALL.into_iter().filter(|p| p.built()).collect();
        assert_eq!(
            built,
            [
                Page::Overview,
                Page::Backups,
                Page::Guard,
                Page::Secrets,
                Page::Relay,
                Page::Notes,
                Page::Memory,
                Page::Skills,
                Page::Decks
            ]
        );
    }

    #[test]
    fn an_action_id_names_its_page() {
        for page in Page::ALL {
            assert_eq!(Page::from_action(page.action()), Some(page));
        }
        assert_eq!(Page::from_action(OPEN), None);
    }

    #[test]
    fn a_status_word_maps_and_an_unknown_one_is_a_failure() {
        assert_eq!(Status::parse("ok"), Status::Ok);
        assert_eq!(Status::parse("warn"), Status::Warn);
        assert_eq!(Status::parse("weird"), Status::Fail);
        let check = |status| Check {
            id: "x".into(),
            status,
            message: String::new(),
            fixable: true,
        };
        let checks = [check(Status::Ok), check(Status::Warn), check(Status::Fail)];
        assert_eq!(tally(&checks), (1, 2));
        assert_eq!(fixable(&checks), 2);
        assert_eq!(summary(&checks), Some((1, 2)));
        assert_eq!(summary(&[]), None, "an empty doctor has no summary");
    }

    #[test]
    fn uptime_reads_the_largest_two_units() {
        let at = |s| crate::agents::epoch(s).unwrap();
        let start = "2026-12-18T08:00:00Z";
        let up = |secs| uptime(start, at(start) + secs);
        assert_eq!(up(20).as_deref(), Some("<1 min"));
        assert_eq!(up(5 * 60 + 59).as_deref(), Some("5 min"));
        assert_eq!(up(3 * 3600 + 12 * 60).as_deref(), Some("3 h 12 min"));
        assert_eq!(
            up(2 * 86_400 + 3 * 3600 + 59 * 60).as_deref(),
            Some("2 d 3 h")
        );
        assert_eq!(uptime(start, at(start) - 1), None, "a start in the future");
        assert_eq!(uptime("yesterday", 10), None);
    }

    #[test]
    fn checked_ago_names_one_unit_and_never_when_absent() {
        let start = "2026-12-18T08:00:00Z";
        let at = crate::agents::epoch(start).unwrap();
        let ago = |secs| checked_ago(Some(start), at + secs);
        assert_eq!(ago(30).as_deref(), Some("<1 min"));
        assert_eq!(ago(5 * 60).as_deref(), Some("5 min"));
        assert_eq!(ago(7 * 3600 + 59 * 60).as_deref(), Some("7 h"));
        assert_eq!(ago(3 * 86_400 + 5 * 3600).as_deref(), Some("3 d"));
        assert_eq!(checked_ago(None, at), None);
        assert_eq!(checked_ago(Some("soon"), at), None);
    }

    #[test]
    fn a_core_that_lists_no_methods_is_tried() {
        let list = |m: &[&str]| m.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(serves(&list(&["hello", "hooks.ls"]), "hooks.ls"));
        assert!(!serves(&list(&["hello"]), "hooks.ls"));
        assert!(serves(&[], "hooks.ls"));
    }

    #[test]
    fn hooks_are_counted_per_source() {
        let counts = HookCounts::from_sources(["user", "local", "user", "weird"]);
        assert_eq!(
            counts,
            HookCounts {
                user: 2,
                project: 0,
                local: 1
            }
        );
        assert_eq!(counts.total(), 3);
        assert_eq!(HookCounts::from_sources([]).total(), 0);
    }

    fn label(page: Page) -> String {
        match page {
            Page::Overview => "Resumen",
            Page::Secrets => "Secretos",
            Page::Notes => "Notes y lecciones",
            page => page.action(),
        }
        .to_string()
    }

    #[test]
    fn find_keeps_the_pages_whose_label_holds_the_query() {
        assert_eq!(find("", label).len(), Page::ALL.len());
        assert_eq!(find("  ", label).len(), Page::ALL.len());
        assert_eq!(find("SECRE", label), vec![Page::Secrets]);
        assert_eq!(find("lecciones", label), vec![Page::Notes]);
        assert!(find("zzz", label).is_empty());
    }

    fn check(status: Status) -> Check {
        Check {
            id: "x".into(),
            status,
            message: String::new(),
            fixable: false,
        }
    }

    #[test]
    fn badges_count_what_the_pages_read_and_nothing_else() {
        use crate::hub_decks::{Chip, Row};
        use crate::hub_secrets::{Entry, Secrets, State};
        let doctor = Load::Ready(vec![
            check(Status::Ok),
            check(Status::Warn),
            check(Status::Fail),
        ]);
        let entry = |state| Entry {
            name: "K".into(),
            state,
            reason: None,
            env: None,
            last_used: None,
        };
        let secrets = Load::Ready(Secrets {
            entries: vec![
                entry(State::Pending),
                entry(State::Missing),
                entry(State::Stored),
            ],
            dokploy: None,
        });
        let row = |chip| Row {
            file: "a.md".into(),
            stem: "a".into(),
            chip,
            slides: None,
            deck: None,
        };
        let decks = Load::Ready(vec![row(Chip::Stale), row(Chip::Fresh)]);
        let (nd, ns, nk) = (Load::Loading, Load::Loading, Load::Loading);
        assert_eq!(
            badge(Page::Overview, &doctor, &ns, &nk),
            Some(("hub.badge.todo", 2))
        );
        assert_eq!(
            badge(Page::Secrets, &nd, &secrets, &nk),
            Some(("hub.badge.waits", 1))
        );
        assert_eq!(
            badge(Page::Decks, &nd, &ns, &decks),
            Some(("hub.badge.stale", 1))
        );
        assert_eq!(badge(Page::Guard, &doctor, &secrets, &decks), None);
        assert_eq!(
            badge(Page::Overview, &nd, &secrets, &decks),
            None,
            "unknown shows none"
        );
        let clean = Load::Ready(vec![check(Status::Ok)]);
        assert_eq!(
            badge(Page::Overview, &clean, &ns, &nk),
            None,
            "zero shows none"
        );
    }
}
