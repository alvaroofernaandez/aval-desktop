//! The Secretos page of the hub (#47): the names core knows, in which state, and the `aval`
//! arguments of its writes. Pure; a value never reaches this module.

/// Where a secret stands for the project's manifest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The code asks for it and an agent requested it.
    Pending,
    /// The code asks for it and the keychain has none.
    Missing,
    Stored,
}

impl State {
    pub fn parse(word: &str) -> Option<State> {
        match word {
            "pending" => Some(State::Pending),
            "missing" => Some(State::Missing),
            "stored" => Some(State::Stored),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub state: State,
    /// Why it was asked for, when core says.
    pub reason: Option<String>,
}

/// What `secrets.ls` knows: the rows, asked-for ones first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Secrets {
    pub entries: Vec<Entry>,
}

impl Secrets {
    /// With a manifest the entries speak; without one every name is stored.
    pub fn new(names: Vec<String>, entries: Vec<Entry>) -> Secrets {
        let mut entries = match entries.is_empty() {
            true => names
                .into_iter()
                .map(|name| Entry {
                    name,
                    state: State::Stored,
                    reason: None,
                })
                .collect(),
            false => entries,
        };
        entries.sort_by_key(|e| e.state == State::Stored);
        Secrets { entries }
    }

    /// The ones somebody asks for: pending or missing.
    pub fn requested(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.state != State::Stored)
    }

    pub fn stored(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.state == State::Stored)
    }
}

/// `aval secrets gen NAME`: a random value, stored without showing it.
pub fn gen_args(name: &str) -> Vec<String> {
    vec!["secrets".into(), "gen".into(), name.into()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, state: State) -> Entry {
        Entry {
            name: name.into(),
            state,
            reason: None,
        }
    }

    #[test]
    fn without_a_manifest_every_name_is_stored() {
        let s = Secrets::new(vec!["A".into(), "B".into()], Vec::new());
        assert_eq!(
            s.entries,
            [entry("A", State::Stored), entry("B", State::Stored)]
        );
        assert_eq!(s.requested().count(), 0);
    }

    #[test]
    fn with_a_manifest_the_entries_speak_and_the_asked_ones_come_first() {
        let entries = vec![
            entry("S", State::Stored),
            entry("P", State::Pending),
            entry("M", State::Missing),
        ];
        let s = Secrets::new(vec!["S".into()], entries);
        let asked: Vec<_> = s.requested().map(|e| e.name.as_str()).collect();
        assert_eq!(asked, ["P", "M"]);
        assert_eq!(s.entries[0].name, "P");
        assert_eq!(s.stored().count(), 1);
    }

    #[test]
    fn states_parse_and_an_unknown_one_does_not() {
        assert_eq!(State::parse("missing"), Some(State::Missing));
        assert_eq!(State::parse("unused"), None);
    }

    #[test]
    fn generating_names_the_secret_and_nothing_else() {
        assert_eq!(gen_args("JWT_SECRET"), ["secrets", "gen", "JWT_SECRET"]);
    }
}
