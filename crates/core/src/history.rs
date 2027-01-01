//! The past-conversations picker, pure: records, fuzzy search, grouping,
//! paging, time labels and tombstones. No I/O and no clock: `now` is an
//! argument. The search follows the ranking idea of core's `history.search`.

pub mod picker;

use serde::{Deserialize, Serialize};

use crate::conversation::Item;
use crate::i18n::{active_locale, format_date, format_relative, t, t_with};

/// Rows per page: "50 de 214".
pub const PAGE: usize = 50;

/// One past conversation, from the desktop's own store or core's `history.search`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub id: String,
    /// `claude`, `openai`, `opencode`, `gemini`.
    pub agent: String,
    /// Absolute path of the project.
    pub project: String,
    pub title: String,
    /// First line of the first answer.
    pub answer: String,
    /// First user message.
    pub prompt: String,
    /// Unknown for conversations that core found.
    pub turns: Option<u32>,
    /// Unix seconds.
    pub last: i64,
    /// Core says it ran inside this workspace's repository, maybe in a subfolder.
    #[serde(skip)]
    pub here: bool,
    /// Core matched it for the search on screen, maybe by a later message than `prompt`.
    #[serde(skip)]
    pub matched: bool,
}

impl Record {
    /// What a conversation held here is kept as: `items` is its transcript and `last` when
    /// it moved, in Unix seconds. None before its first message.
    pub fn of(id: &str, agent: &str, project: &str, items: &[Item], last: i64) -> Option<Record> {
        let mut said = items.iter().filter_map(|i| match i {
            Item::User(text) => Some(text),
            _ => None,
        });
        let prompt = said.next()?.clone();
        let answer = items.iter().find_map(|i| match i {
            Item::Answer(a) => Some(first_line(&a.text)),
            _ => None,
        });
        Some(Record {
            id: id.into(),
            agent: agent.into(),
            project: project.into(),
            title: first_line(&prompt),
            answer: answer.unwrap_or_default(),
            prompt,
            turns: Some(1 + said.count() as u32),
            last,
            ..Record::default()
        })
    }
}

fn first_line(text: &str) -> String {
    let mut lines = text.lines().map(str::trim);
    lines.find(|l| !l.is_empty()).unwrap_or_default().into()
}

/// A piece of a row's second line; `hit` pieces are the matched words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    pub hit: bool,
}

/// A record that passed the search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Index into the records given to [`list`].
    pub index: usize,
    /// The second line: the answer, or "tú: …" with the matches when the user's text matched.
    pub parts: Vec<Part>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// This workspace's conversations first, then the other projects'.
    pub here: Vec<Hit>,
    pub other: Vec<Hit>,
    /// Rows shown and rows that match.
    pub shown: usize,
    pub total: usize,
    pub searching: bool,
    /// Core holds more than these: the total is a floor ("200+").
    pub unread: bool,
}

impl Listing {
    /// The rows in the order they are drawn and selected: this workspace, then the others.
    pub fn order(&self) -> Vec<&Hit> {
        self.here.iter().chain(&self.other).collect()
    }

    /// An older page exists: here, or in core (a search has none there).
    pub fn more(&self) -> bool {
        self.shown < self.total || (self.unread && !self.searching)
    }

    /// "50 de 214", or "3 resultados" while searching; "200+" when core holds more.
    pub fn count_label(&self) -> String {
        let n = format!("{}{}", self.total, if self.unread { "+" } else { "" });
        if !self.searching {
            return t_with(
                "history.count.page",
                &[("shown", &self.shown.to_string()), ("total", &n)],
            );
        }
        let form = if self.total == 1 { "one" } else { "other" };
        t_with(&format!("history.count.results.{form}"), &[("n", &n)])
    }
}

/// Agents whose ACP does not offer `loadSession`, as the board draws them.
/// unverified: the real answer is the `initialize` result of #39.
const NO_LOAD: [&str; 1] = ["opencode"];

pub fn can_resume(agent: &str) -> bool {
    !NO_LOAD.contains(&agent)
}

/// The records minus the deleted ids: core still reports a deleted Claude Code
/// conversation, so the desktop keeps its ids.
pub fn live(records: Vec<Record>, tombstones: &[String]) -> Vec<Record> {
    records
        .into_iter()
        .filter(|r| !tombstones.contains(&r.id))
        .collect()
}

// How well one query word matches a term, best first.
const EXACT: i32 = 5;
const PREFIX: i32 = 4;
const INSIDE: i32 = 3;
const TYPO: i32 = 2;
const SUBSEQUENCE: i32 = 1;
/// A word found in the first prompt, the best summary of a conversation.
const PROMPT_BONUS: i32 = 2;

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2)
        .map(str::to_string)
        .collect()
}

fn one_edit(a: &[char], b: &[char]) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if long.len() - short.len() > 1 {
        return false;
    }
    let at = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    if short.len() == long.len() {
        return at < short.len() && short[at + 1..] == long[at + 1..];
    }
    short[at..] == long[at + 1..]
}

fn subsequence(w: &str, t: &str) -> bool {
    let mut rest = t.chars();
    w.chars().all(|c| rest.any(|x| x == c))
}

fn match_term(w: &str, t: &str) -> i32 {
    let (wl, tl) = (w.chars().count(), t.chars().count());
    if w == t {
        EXACT
    } else if t.starts_with(w) {
        PREFIX
    } else if t.contains(w) {
        INSIDE
    } else if wl >= 3
        && wl.abs_diff(tl) <= 2
        && one_edit(
            &w.chars().collect::<Vec<_>>(),
            &t.chars().collect::<Vec<_>>(),
        )
    {
        TYPO
    } else if wl >= 3 && subsequence(w, t) {
        SUBSEQUENCE
    } else {
        0
    }
}

/// Sum of the best match of every query word; `None` when one word matches nothing.
fn score(r: &Record, query: &[String]) -> Option<i32> {
    let terms = words(&format!("{} {}", r.title, r.prompt));
    let prompt = r.prompt.to_lowercase();
    query.iter().try_fold(0, |total, w| {
        let best = terms.iter().map(|t| match_term(w, t)).max()?;
        (best > 0).then(|| {
            total
                + best
                + if prompt.contains(w.as_str()) {
                    PROMPT_BONUS
                } else {
                    0
                }
        })
    })
}

/// "tú: …" with the words the search matched, or `None` when the prompt has none.
fn user_parts(prompt: &str, query: &[String]) -> Option<Vec<Part>> {
    let mut parts: Vec<Part> = vec![Part {
        text: t("history.you"),
        hit: false,
    }];
    let mut any = false;
    let mut push = |text: &str, hit: bool| match parts.last_mut() {
        Some(p) if p.hit == hit => p.text.push_str(text),
        _ => parts.push(Part {
            text: text.to_string(),
            hit,
        }),
    };
    let mut word = String::new();
    for c in prompt.chars().chain(std::iter::once(' ')) {
        if c.is_alphanumeric() {
            word.push(c);
            continue;
        }
        let hit = word.chars().count() >= 2
            && query
                .iter()
                .any(|q| match_term(q, &word.to_lowercase()) >= TYPO);
        any |= hit;
        push(&word, hit);
        word.clear();
        push(&c.to_string(), false);
    }
    if let Some(p) = parts.last_mut() {
        p.text = p.text.trim_end().to_string();
    }
    any.then_some(parts)
}

fn plain(text: &str) -> Vec<Part> {
    vec![Part {
        text: text.to_string(),
        hit: false,
    }]
}

/// The picker's rows for `text` (empty lists everything, newest first).
/// `workspace` is the project path of this window; `pages` is how many pages of [`PAGE`] are loaded.
pub fn list(records: &[Record], text: &str, workspace: &str, pages: usize) -> Listing {
    let query = words(text);
    let searching = !text.trim().is_empty();
    let mut found: Vec<(i32, usize)> = records
        .iter()
        .enumerate()
        .filter_map(|(i, r)| match searching {
            true => score(r, &query).or(r.matched.then_some(0)).map(|s| (s, i)),
            false => Some((0, i)),
        })
        .collect();
    let here = |r: &Record| r.here || r.project == workspace;
    // The record list is not assumed sorted. A search ranks by score; a plain list puts this
    // workspace first, so page one never shows other projects while its own rows wait on page two.
    found.sort_by_key(|(s, i)| {
        let away = !searching && !here(&records[*i]);
        (
            away,
            std::cmp::Reverse(*s),
            std::cmp::Reverse(records[*i].last),
        )
    });
    let total = found.len();
    found.truncate(pages.max(1) * PAGE);
    let mut listing = Listing {
        shown: found.len(),
        total,
        searching,
        ..Listing::default()
    };
    // Groups keep their own order, so a stable partition does the grouping.
    for (_, index) in found {
        let r = &records[index];
        let parts = searching
            .then(|| user_parts(&r.prompt, &query))
            .flatten()
            .unwrap_or_else(|| plain(&r.answer));
        let group = if here(r) {
            &mut listing.here
        } else {
            &mut listing.other
        };
        group.push(Hit { index, parts });
    }
    listing
}

/// "14 turnos"; empty when the count is unknown.
pub fn turns_label(turns: Option<u32>) -> String {
    let Some(n) = turns else { return String::new() };
    let form = if n == 1 { "one" } else { "other" };
    t_with(&format!("history.turns.{form}"), &[("n", &n.to_string())])
}

/// "hace 12 min", "hace 2 h", "ayer, 18:40", "5 dic". `now` and `last` are unix
/// seconds; `utc_offset` is the local offset in seconds.
pub fn when_label(last: i64, now: i64, utc_offset: i32) -> String {
    let locale = active_locale();
    let day = |at: i64| (at + i64::from(utc_offset)).div_euclid(86_400);
    match day(now) - day(last) {
        _ if now - last < 3600 => format_relative(locale, now, last),
        0 => format_relative(locale, now, last),
        1 => {
            let secs = (last + i64::from(utc_offset)).rem_euclid(86_400);
            let time = format!("{:02}:{:02}", secs / 3600, secs % 3600 / 60);
            t_with("history.when.yesterday", &[("time", &time)])
        }
        _ => format_date(locale, last, utc_offset),
    }
}

/// The last path segment: the short project name on "other project" rows.
pub fn project_name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

/// The desktop's own record file (`history.json`): what it started or renamed,
/// and the ids it deleted. The deleted ids stay because core has no delete and
/// would list them again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub records: Vec<Record>,
    pub deleted: Vec<String>,
}

pub struct Loaded {
    pub store: Store,
    pub invalid: Option<String>,
}

impl Store {
    /// Adds the record, or replaces the one with its id; a deleted id is not brought back.
    pub fn upsert(&mut self, record: Record) {
        if self.deleted.contains(&record.id) {
            return;
        }
        match self.records.iter_mut().find(|r| r.id == record.id) {
            Some(r) => *r = record,
            None => self.records.push(record),
        }
    }

    /// Keeps the conversation as it goes, under the title it already had here or in `past`.
    pub fn note(&mut self, mut record: Record, past: Option<&Record>) {
        let known = self.records.iter().find(|r| r.id == record.id);
        if let Some(known) = known.or(past) {
            record.title = known.title.clone();
        }
        self.upsert(record);
    }

    /// Keeps `record` under a new title; false for an empty title.
    pub fn rename(&mut self, record: &Record, title: &str) -> bool {
        let title = title.trim();
        if title.is_empty() {
            return false;
        }
        let known = self.records.iter().find(|r| r.id == record.id);
        self.upsert(Record {
            title: title.to_string(),
            ..known.unwrap_or(record).clone()
        });
        true
    }

    pub fn delete(&mut self, id: &str) {
        self.records.retain(|r| r.id != id);
        if !self.deleted.iter().any(|d| d == id) {
            self.deleted.push(id.to_string());
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// `None` is a missing file. An invalid one gives an empty store and says
    /// why, so the app leaves the file as it is.
    pub fn from_json(text: Option<&str>) -> Loaded {
        let parsed = text.map(serde_json::from_str::<Store>);
        match parsed {
            None => Loaded {
                store: Store::default(),
                invalid: None,
            },
            Some(Ok(store)) => Loaded {
                store,
                invalid: None,
            },
            Some(Err(why)) => Loaded {
                store: Store::default(),
                invalid: Some(why.to_string()),
            },
        }
    }

    /// Our records, then what core found that we do not have, minus the deleted. Ours keep
    /// their title and answer, and take from core when they last ran and whether they match.
    pub fn merged(&self, found: Vec<Record>) -> Vec<Record> {
        let mut all = self.records.clone();
        for r in &mut all {
            let core = found.iter().find(|f| f.id == r.id);
            r.here = core.is_some_and(|f| f.here);
            r.matched = core.is_some_and(|f| f.matched);
            r.last = core.map_or(r.last, |f| f.last.max(r.last));
        }
        all.extend(
            found
                .into_iter()
                .filter(|f| !self.records.iter().any(|r| r.id == f.id)),
        );
        live(all, &self.deleted)
    }
}
