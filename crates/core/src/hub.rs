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

    /// Whether the page ships; each page issue turns its row on.
    pub fn built(self) -> bool {
        self == Page::Overview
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The board's nav: 4 groups; the issue lists 10 page ids (its "nine" is a miscount).
    #[test]
    fn nav_has_four_groups_and_nine_pages() {
        assert_eq!(NAV.len(), 4);
        let pages: usize = NAV.iter().map(|g| g.pages.len()).sum();
        assert_eq!(pages, 10);
    }

    #[test]
    fn the_nav_lists_every_page_once_and_only_resumen_is_built() {
        let listed: Vec<Page> = NAV.iter().flat_map(|g| g.pages.iter().copied()).collect();
        assert_eq!(listed, Page::ALL);
        let built: Vec<Page> = Page::ALL.into_iter().filter(|p| p.built()).collect();
        assert_eq!(built, [Page::Overview]);
    }

    #[test]
    fn an_action_id_names_its_page() {
        for page in Page::ALL {
            assert_eq!(Page::from_action(page.action()), Some(page));
        }
        assert_eq!(Page::from_action(OPEN), None);
    }
}
