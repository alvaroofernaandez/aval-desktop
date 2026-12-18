//! The Notes y lecciones page of the hub (#50): the notes by kind, the limits the CLI keeps,
//! the check a note passes before `aval notes add` runs, and the arguments and verdicts of
//! `aval lesson test` and `aval insights --propose`. Pure.

use crate::hub_run::Outcome;
use crate::i18n::t;

/// Notes the file keeps, bytes of the file and days a note lives (aval `internal/agent/notes`).
pub const MAX_NOTES: usize = 25;
pub const MAX_BYTES: usize = 2048;
pub const MAX_DAYS: i64 = 60;
/// Characters of a lesson body.
pub const MAX_BODY: usize = 1200;

/// What a note is for, in the order the page shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Next,
    Gotcha,
    Decision,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Next, Kind::Gotcha, Kind::Decision];

    /// The word of `notes.ls` and of `aval notes add`.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Next => "next",
            Kind::Gotcha => "gotcha",
            Kind::Decision => "decision",
        }
    }

    pub fn parse(word: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.word() == word)
    }

    /// The group title: "Siguiente paso", "Trampa", "Decisión".
    pub fn label(self) -> String {
        t(&format!("hub.notes.kind.{}", self.word()))
    }

    /// The short name on the add form's toggle.
    pub fn short(self) -> String {
        t(&format!("hub.notes.kind.{}.short", self.word()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// `YYYY-MM-DD`.
    pub date: String,
    pub kind: Kind,
    pub text: String,
    pub evidence: Option<String>,
}

impl Note {
    /// Bytes of its line in the notes file: `- [date] kind: text (evidence: path)\n`.
    fn bytes(&self) -> usize {
        let evidence = self
            .evidence
            .as_ref()
            .map_or(0, |e| " (evidence: )".len() + e.len());
        "- [] : \n".len() + self.date.len() + self.kind.word().len() + self.text.len() + evidence
    }
}

/// The notes of `notes.ls`, as the file holds them (oldest first).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    pub notes: Vec<Note>,
}

/// How full the notes file is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    pub count: usize,
    pub bytes: usize,
    /// Age in days of the oldest note.
    pub oldest: Option<i64>,
}

impl Notes {
    /// A kind this client does not know is left out, never guessed.
    pub fn new(rows: impl IntoIterator<Item = (String, String, String, Option<String>)>) -> Notes {
        let notes = rows
            .into_iter()
            .filter_map(|(date, kind, text, evidence)| {
                Some(Note {
                    date,
                    kind: Kind::parse(&kind)?,
                    text,
                    evidence,
                })
            })
            .collect();
        Notes { notes }
    }

    /// The notes of `kind`, newest first; the later line wins a same-day tie.
    pub fn of(&self, kind: Kind) -> Vec<&Note> {
        let mut found: Vec<&Note> = self.notes.iter().filter(|n| n.kind == kind).collect();
        found.reverse();
        found.sort_by(|a, b| b.date.cmp(&a.date));
        found
    }

    /// `today` is days since 1970-01-01.
    pub fn limits(&self, today: i64) -> Limits {
        Limits {
            count: self.notes.len(),
            bytes: self.notes.iter().map(Note::bytes).sum(),
            oldest: self
                .notes
                .iter()
                .filter_map(|n| days(&n.date))
                .min()
                .map(|d| today - d),
        }
    }
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date.
pub fn days(date: &str) -> Option<i64> {
    let mut parts = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    // Hinnant's days_from_civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Whether `text` looks like a credential: the page refuses it before the CLI runs, and
/// the CLI has the last word.
pub fn looks_secret(text: &str) -> bool {
    const PREFIXES: [&str; 11] = [
        "sk-",
        "sk_",
        "pk_",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "xox",
        "AKIA",
        "AIza",
        "glpat-",
    ];
    const KEYS: [&str; 5] = ["password", "passwd", "secret", "token", "api_key"];
    if text.contains("PRIVATE KEY-----") {
        return true;
    }
    text.split_whitespace().any(|word| {
        let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '=');
        let value = match word.split_once('=') {
            Some((key, value)) if KEYS.iter().any(|k| key.to_lowercase().contains(k)) => {
                return value.len() >= 6;
            }
            _ => word,
        };
        let token = value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-+=".contains(c));
        let mixed = value.chars().any(|c| c.is_ascii_digit())
            && value.chars().any(|c| c.is_ascii_alphabetic());
        token
            && ((value.len() >= 16 && PREFIXES.iter().any(|p| value.starts_with(p)))
                || (value.len() >= 32 && mixed))
    })
}

/// A lesson of `lessons.ls`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lesson {
    pub name: String,
    pub paths: Vec<String>,
    /// Command patterns as written (regex sources).
    pub commands: Vec<String>,
    pub body: String,
}

impl Lesson {
    /// Characters of the body, against [`MAX_BODY`].
    pub fn chars(&self) -> usize {
        self.body.chars().count()
    }
}

/// A lesson being written on the page, before `aval lesson add` has the say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub name: String,
    /// One command pattern (regex source).
    pub command: String,
    pub body: String,
}

/// What a draft is already known to get wrong; the CLI stays the truth.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The body has this many characters, over [`MAX_BODY`].
    TooLong(usize),
    /// The pattern has no literal to hold on to, so it would match every command.
    MatchesAll,
}

impl Draft {
    pub fn chars(&self) -> usize {
        self.body.chars().count()
    }

    pub fn problems(&self) -> Vec<Problem> {
        let mut found = Vec::new();
        if self.chars() > MAX_BODY {
            found.push(Problem::TooLong(self.chars()));
        }
        let command = self.command.trim();
        if !command.is_empty() && !command.chars().any(char::is_alphanumeric) {
            found.push(Problem::MatchesAll);
        }
        found
    }

    /// Whether Guardar may run: a name, a trigger, a body and nothing known wrong.
    pub fn ready(&self) -> bool {
        ![&self.name, &self.command, &self.body]
            .iter()
            .any(|f| f.trim().is_empty())
            && self.problems().is_empty()
    }
}

/// `aval lesson add NAME --commands REGEX --body-file FILE`.
pub fn lesson_add_args(draft: &Draft, body_file: &str) -> Vec<String> {
    [
        "lesson",
        "add",
        draft.name.trim(),
        "--commands",
        draft.command.trim(),
        "--body-file",
        body_file,
    ]
    .map(String::from)
    .into()
}

/// `aval notes add KIND TEXT [--evidence PATH]`.
pub fn add_args(kind: Kind, text: &str, evidence: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = ["notes", "add", kind.word(), text.trim()]
        .map(String::from)
        .into();
    if let Some(path) = evidence.map(str::trim).filter(|p| !p.is_empty()) {
        args.extend(["--evidence".to_string(), path.to_string()]);
    }
    args
}

/// `aval lesson test NAME --payload FILE`.
pub fn test_args(name: &str, payload: &str) -> Vec<String> {
    ["lesson", "test", name, "--payload", payload]
        .map(String::from)
        .into()
}

/// The PreToolUse payload of a Bash call `command`, as `aval lesson test` reads it.
pub fn test_payload(command: &str) -> String {
    serde_json::json!({"tool_name": "Bash", "tool_input": {"command": command}}).to_string()
}

/// What `aval lesson test` said about the command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The lesson reaches the agent.
    Fires,
    Quiet,
    /// The CLI said something else: shown as it came.
    Error(String),
}

/// The verdict is the first line of stdout: the exit code is not it, because a single
/// payload always ends non-zero (the CLI wants one that fires and one that does not).
pub fn verdict(out: &Outcome) -> Verdict {
    let first = out.stdout.lines().next().unwrap_or("");
    match first.split_whitespace().next() {
        Some("fires") => Verdict::Fires,
        Some("quiet") => Verdict::Quiet,
        _ => Verdict::Error(match out.stderr.trim() {
            "" => out.stdout.trim().to_string(),
            err => err.to_string(),
        }),
    }
}

/// `aval insights --propose`.
pub fn propose_args() -> Vec<String> {
    ["insights", "--propose"].map(String::from).into()
}

/// The lessons `aval insights --propose` drafted: `proposed N lesson(s) in PATH`, none
/// when it said there was not enough evidence.
pub fn proposed(out: &Outcome) -> usize {
    out.stdout
        .lines()
        .find_map(|l| l.strip_prefix("proposed "))
        .and_then(|rest| rest.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(date: &str, kind: Kind, text: &str, evidence: Option<&str>) -> Note {
        Note {
            date: date.into(),
            kind,
            text: text.into(),
            evidence: evidence.map(Into::into),
        }
    }

    fn out(stdout: &str, stderr: &str) -> Outcome {
        Outcome {
            code: Some(1),
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    }

    #[test]
    fn kind_maps_to_spanish_label() {
        let labels: Vec<_> = Kind::ALL.map(Kind::label).into();
        assert_eq!(labels, ["Siguiente paso", "Trampa", "Decisión"]);
        assert_eq!(Kind::parse("gotcha"), Some(Kind::Gotcha));
        assert_eq!(Kind::parse("idea"), None);
    }

    #[test]
    fn secret_looking_text_is_rejected_and_plain_text_is_not() {
        assert!(looks_secret("la clave es sk-test-0000000000000000"));
        assert!(looks_secret("usa ghp_abcdefghijklmnopqrstuv"));
        assert!(looks_secret("password=hunter22"));
        assert!(looks_secret("-----BEGIN RSA PRIVATE KEY-----"));
        assert!(looks_secret("a1b2c3d4e5f6a7b8c9d0a1b2c3d4e5f6"));
        assert!(!looks_secret(
            "La reconexión se reinicia tras conectar bien"
        ));
        assert!(!looks_secret(
            "el token vive en crates/protocol/src/link.rs"
        ));
        assert!(!looks_secret("sk-short"));
    }

    #[test]
    fn a_kind_lists_newest_first_and_an_unknown_kind_is_left_out() {
        let row = |d: &str, k: &str, t: &str| (d.to_string(), k.to_string(), t.to_string(), None);
        let notes = Notes::new([
            row("2026-12-05", "gotcha", "old"),
            row("2026-12-08", "gotcha", "a"),
            row("2026-12-08", "gotcha", "b"),
            row("2026-12-01", "idea", "gone"),
        ]);
        let texts: Vec<_> = notes
            .of(Kind::Gotcha)
            .iter()
            .map(|n| n.text.as_str())
            .collect();
        assert_eq!(texts, ["b", "a", "old"]);
        assert_eq!(notes.notes.len(), 3);
    }

    #[test]
    fn limits_count_the_file_the_cli_writes() {
        let notes = Notes {
            notes: vec![
                note("2026-10-08", Kind::Next, "uno", None),
                note("2026-12-08", Kind::Decision, "dos", Some("docs/a.md")),
            ],
        };
        let today = days("2026-12-18").unwrap();
        let l = notes.limits(today);
        // "- [2026-10-08] next: uno\n" is 25 bytes; the second adds " (evidence: docs/a.md)".
        assert_eq!((l.count, l.bytes, l.oldest), (2, 25 + 29 + 22, Some(71)));
        assert_eq!(Notes::default().limits(today).oldest, None);
    }

    #[test]
    fn dates_count_days_from_the_epoch() {
        assert_eq!(days("1970-01-02"), Some(1));
        assert_eq!(days("2026-12-18"), Some(20_805));
        assert_eq!(days("nope"), None);
    }

    #[test]
    fn the_add_arguments_carry_the_kind_word_the_text_and_the_evidence() {
        assert_eq!(
            add_args(Kind::Gotcha, " hay una trampa ", Some("src/a.rs")),
            [
                "notes",
                "add",
                "gotcha",
                "hay una trampa",
                "--evidence",
                "src/a.rs"
            ]
        );
        assert_eq!(
            add_args(Kind::Next, "x", Some("  ")),
            ["notes", "add", "next", "x"]
        );
    }

    #[test]
    fn the_test_payload_is_a_bash_call_and_the_arguments_name_the_file() {
        // Compared as JSON: key order depends on serde_json's `preserve_order` feature.
        let payload: serde_json::Value =
            serde_json::from_str(&test_payload("git push \"x\"")).unwrap();
        assert_eq!(
            payload,
            serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "git push \"x\""}})
        );
        assert_eq!(
            test_args("git-push", "/tmp/p.json"),
            ["lesson", "test", "git-push", "--payload", "/tmp/p.json"]
        );
    }

    #[test]
    fn the_verdict_is_the_first_line_whatever_the_exit_code() {
        assert_eq!(
            verdict(&out("fires  git push\n1 fire, 0 quiet\n", "e")),
            Verdict::Fires
        );
        assert_eq!(
            verdict(&out("quiet  ls\n0 fire, 1 quiet\n", "")),
            Verdict::Quiet
        );
        assert_eq!(
            verdict(&out("", "lesson: no such lesson\n")),
            Verdict::Error("lesson: no such lesson".into())
        );
    }

    #[test]
    fn proposed_reads_the_count_or_says_none() {
        let ok = out(
            "proposed 2 lesson(s) in /c/p.patch\n  a  k  3 occurrences\n",
            "",
        );
        assert_eq!(proposed(&ok), 2);
        assert_eq!(
            proposed(&out("not enough evidence to propose a lesson: x\n", "")),
            0
        );
    }

    #[test]
    fn a_lesson_counts_characters_not_bytes() {
        let l = Lesson {
            name: "n".into(),
            paths: vec![],
            commands: vec![],
            body: "ñandú".into(),
        };
        assert_eq!(l.chars(), 5);
    }

    #[test]
    fn a_draft_over_the_limit_or_matching_everything_is_flagged() {
        let draft = |command: &str, chars: usize| Draft {
            name: "n".into(),
            command: command.into(),
            body: "x".repeat(chars),
        };
        assert_eq!(draft("git push", 1200).problems(), []);
        assert_eq!(
            draft("/./", 1342).problems(),
            [Problem::TooLong(1342), Problem::MatchesAll]
        );
        assert!(!draft(".*", 10).ready());
        assert!(draft("git push", 10).ready());
        assert!(!Draft::default().ready());
    }

    #[test]
    fn lesson_add_names_the_lesson_its_trigger_and_body_file() {
        let d = Draft {
            name: " Antes de un push ".into(),
            command: "git push".into(),
            body: "b".into(),
        };
        assert_eq!(
            lesson_add_args(&d, "/tmp/b.md"),
            [
                "lesson",
                "add",
                "Antes de un push",
                "--commands",
                "git push",
                "--body-file",
                "/tmp/b.md"
            ]
        );
    }
}
