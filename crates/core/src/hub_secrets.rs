//! The Secretos page of the hub (#47): the names core knows, in which state, and the `aval`
//! arguments of its writes. Pure; a value never reaches this module.

use crate::hub_run::Env;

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
    /// The environment it is for; none is every one.
    pub env: Option<Env>,
    /// RFC 3339: the newest `aval secrets exec` that injected it.
    pub last_used: Option<String>,
}

/// Where `aval secrets push dokploy` last pushed the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub url: String,
    pub app: String,
    /// RFC 3339: when it was pushed; none when core does not say.
    pub pushed: Option<String>,
}

/// What `secrets.ls` knows: the rows, asked-for ones first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Secrets {
    pub entries: Vec<Entry>,
    pub dokploy: Option<Target>,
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
                    env: None,
                    last_used: None,
                })
                .collect(),
            false => entries,
        };
        entries.sort_by_key(|e| e.state == State::Stored);
        Secrets {
            entries,
            dokploy: None,
        }
    }

    /// What the `env` tab lists: the entries for it and the ones for every environment.
    pub fn in_env(&self, env: Env) -> Secrets {
        let entries = self
            .entries
            .iter()
            .filter(|e| e.env.is_none_or(|e| e == env));
        Secrets {
            entries: entries.cloned().collect(),
            dokploy: self.dokploy.clone(),
        }
    }

    /// The only environment `name` is for; none is every one. Two entries may share a name, one
    /// per environment, and aval limits a name the manifest does not list to none.
    pub fn only_env(&self, name: &str) -> Option<Env> {
        let mut envs = self.entries.iter().filter(|e| e.name == name);
        let first = envs.next()?.env?;
        envs.all(|e| e.env == Some(first)).then_some(first)
    }

    /// The stored names `aval secrets push dokploy` sends for `env`.
    pub fn push_names(&self, env: Env) -> Vec<String> {
        let stored = self.in_env(env);
        stored.stored().map(|e| e.name.clone()).collect()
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
            env: None,
            last_used: None,
        }
    }

    fn for_env(name: &str, state: State, env: Env) -> Entry {
        Entry {
            env: Some(env),
            ..entry(name, state)
        }
    }

    #[test]
    fn a_tab_lists_its_environment_and_the_shared_names() {
        let s = Secrets::new(
            vec![],
            vec![
                for_env("DEV_ONLY", State::Stored, Env::Dev),
                for_env("PROD_ONLY", State::Stored, Env::Prod),
                entry("BOTH", State::Stored),
            ],
        );
        let names =
            |env| -> Vec<String> { s.in_env(env).entries.into_iter().map(|e| e.name).collect() };
        assert_eq!(names(Env::Dev), ["DEV_ONLY", "BOTH"]);
        assert_eq!(names(Env::Prod), ["PROD_ONLY", "BOTH"]);
    }

    #[test]
    fn a_name_is_for_one_environment_only_when_all_its_entries_are() {
        let s = Secrets::new(
            vec![],
            vec![
                for_env("DEV_TWICE", State::Stored, Env::Dev),
                for_env("DEV_TWICE", State::Stored, Env::Dev),
                for_env("SPLIT", State::Stored, Env::Dev),
                for_env("SPLIT", State::Stored, Env::Prod),
                for_env("WIDER", State::Stored, Env::Prod),
                entry("WIDER", State::Stored),
                entry("SHARED", State::Stored),
            ],
        );
        let envs = ["DEV_TWICE", "SPLIT", "WIDER", "SHARED", "UNLISTED"].map(|n| s.only_env(n));
        assert_eq!(envs, [Some(Env::Dev), None, None, None, None]);
    }

    #[test]
    fn a_push_sends_the_stored_names_of_its_environment_only() {
        let s = Secrets::new(
            vec![],
            vec![
                for_env("DEV_KEY", State::Stored, Env::Dev),
                for_env("DEV_MISSING", State::Missing, Env::Dev),
                for_env("PROD_KEY", State::Stored, Env::Prod),
            ],
        );
        assert_eq!(s.push_names(Env::Dev), ["DEV_KEY"]);
        assert_eq!(s.push_names(Env::Prod), ["PROD_KEY"]);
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
