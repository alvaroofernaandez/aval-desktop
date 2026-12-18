//! Copias de seguridad (#48): the row each backup shows, the plain origin, the
//! `aval dev ls` fallback and the arguments of the writes. Pure.

use crate::hub::checked_ago;

/// One run of `backups.ls`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Backup {
    pub id: String,
    /// RFC 3339; a legacy run has the zero time.
    pub time: String,
    pub entries: u32,
    pub pinned: bool,
    pub failed: bool,
    pub pending: bool,
    pub legacy: bool,
    pub reason: Option<String>,
    pub origin: Option<String>,
    pub size: Option<u64>,
    pub paths: Vec<String>,
}

/// What made a backup, in plain words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    None,
    /// The copy key of a command aval knows.
    Known(&'static str),
    /// A command a newer aval adds: shown as it came.
    Other(String),
}

/// Why a row carries a warn chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warn {
    Failed,
    Pending,
}

/// What a row of the list shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    /// `2 min`, `3 d`: the page says "hace {time}". None for a run without a time.
    pub ago: Option<String>,
    pub origin: Origin,
    /// None for a legacy run: it has no list of files.
    pub files: Option<u32>,
    /// `38 MB`; none when core says no size.
    pub size: Option<String>,
    /// The newest run: "la última".
    pub latest: bool,
    pub pinned: bool,
    pub warn: Option<Warn>,
}

/// The copy key of the command that made a backup; none for one aval does not know.
pub fn origin_key(origin: &str) -> Option<&'static str> {
    Some(match origin {
        "doctor --fix" => "hub.backups.origin.doctor",
        "sync" => "hub.backups.origin.sync",
        "update" => "hub.backups.origin.update",
        "secrets import" => "hub.backups.origin.secrets_import",
        "uninstall" => "hub.backups.origin.uninstall",
        _ => return None,
    })
}

/// The rows, newest first as core lists them; the first is the latest.
pub fn rows(backups: &[Backup], now: u64) -> Vec<Row> {
    backups
        .iter()
        .enumerate()
        .map(|(i, b)| Row {
            id: b.id.clone(),
            ago: match b.legacy {
                true => None,
                false => checked_ago(Some(&b.time), now),
            },
            origin: match b.origin.as_deref() {
                None | Some("") => Origin::None,
                Some(o) => {
                    origin_key(o).map_or_else(|| Origin::Other(o.to_string()), Origin::Known)
                }
            },
            files: (!b.legacy).then_some(b.entries),
            size: b.size.map(size_text),
            latest: i == 0,
            pinned: b.pinned,
            warn: match (b.failed, b.pending) {
                (true, _) => Some(Warn::Failed),
                (false, true) => Some(Warn::Pending),
                _ => None,
            },
        })
        .collect()
}

/// Bytes as `812 B`, `4 KB`, `38 MB`, `2 GB` (1024 steps, rounded).
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 3] = ["KB", "MB", "GB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let (mut value, mut unit) = (bytes as f64 / 1024., 0);
    while value >= 1024. && unit < UNITS.len() - 1 {
        value /= 1024.;
        unit += 1;
    }
    format!("{} {}", value.round(), UNITS[unit])
}

/// One sandbox of `aval dev`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sandbox {
    pub name: String,
    pub root: String,
    pub ready: bool,
}

/// Reads `aval dev ls` (`LC_ALL=C`): `<name> <ready|incomplete> <root>` per line.
pub fn parse_dev_ls(text: &str) -> Vec<Sandbox> {
    text.lines()
        .filter_map(|line| {
            // Padded columns, and the root may hold spaces.
            let (name, rest) = line.trim().split_once(char::is_whitespace)?;
            let (state, root) = rest.trim_start().split_once(char::is_whitespace)?;
            let root = root.trim_start();
            let ready = match state {
                "ready" => true,
                "incomplete" => false,
                _ => return None,
            };
            Some(Sandbox {
                name: name.to_string(),
                root: root.to_string(),
                ready,
            })
        })
        .collect()
}

/// The fallback for a core without `dev.ls`: `aval dev ls`.
pub fn dev_ls() -> Vec<String> {
    vec!["dev".to_string(), "ls".to_string()]
}

/// Restaurar: `aval restore <id>`.
pub fn restore(id: &str) -> Vec<String> {
    vec!["restore".to_string(), id.to_string()]
}

/// Reiniciar: `aval dev reset --name=<name>`.
pub fn dev_reset(name: &str) -> Vec<String> {
    vec!["dev".into(), "reset".into(), format!("--name={name}")]
}

/// Eliminar: `aval dev rm --name=<name>`.
pub fn dev_rm(name: &str) -> Vec<String> {
    vec!["dev".into(), "rm".into(), format!("--name={name}")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backup(id: &str) -> Backup {
        Backup {
            id: id.into(),
            time: "2026-12-18T10:00:00Z".into(),
            entries: 3,
            ..Backup::default()
        }
    }

    #[test]
    fn origin_maps_to_plain_spanish() {
        let key = origin_key;
        assert_eq!(key("doctor --fix"), Some("hub.backups.origin.doctor"));
        assert_eq!(key("sync"), Some("hub.backups.origin.sync"));
        assert_eq!(key("update"), Some("hub.backups.origin.update"));
        assert_eq!(
            key("secrets import"),
            Some("hub.backups.origin.secrets_import")
        );
        assert_eq!(key("uninstall"), Some("hub.backups.origin.uninstall"));
        assert_eq!(key("from-the-future"), None);
        for k in ["doctor", "sync", "update", "secrets_import", "uninstall"] {
            let key = format!("hub.backups.origin.{k}");
            assert!(crate::i18n::has_key(&key), "{key}");
        }
    }

    #[test]
    fn the_first_row_is_the_latest_and_a_failed_or_pending_one_warns() {
        let at = crate::agents::epoch("2026-12-18T10:02:00Z").unwrap();
        let mut failed = backup("b2");
        failed.failed = true;
        failed.pinned = true;
        failed.origin = Some("doctor --fix".into());
        failed.size = Some(38 * 1024 * 1024);
        let mut pending = backup("b1");
        pending.pending = true;
        pending.origin = Some("brand-new".into());
        let rows = rows(&[failed, pending, backup("b0")], at);
        let latest = rows.iter().map(|r| r.latest).collect::<Vec<_>>();
        assert_eq!(latest, [true, false, false]);
        assert_eq!(rows[0].ago.as_deref(), Some("2 min"));
        assert_eq!(rows[0].origin, Origin::Known("hub.backups.origin.doctor"));
        assert_eq!(
            (rows[0].files, rows[0].size.as_deref()),
            (Some(3), Some("38 MB"))
        );
        assert!(rows[0].pinned && !rows[1].pinned);
        assert_eq!(rows[0].warn, Some(Warn::Failed));
        assert_eq!(rows[1].warn, Some(Warn::Pending));
        assert_eq!(rows[1].origin, Origin::Other("brand-new".into()));
        assert_eq!((rows[2].warn, rows[2].origin.clone()), (None, Origin::None));
    }

    #[test]
    fn a_legacy_row_hides_its_files_size_and_time() {
        let legacy = Backup {
            id: "old".into(),
            time: "0001-01-01T00:00:00Z".into(),
            legacy: true,
            ..Backup::default()
        };
        let rows = rows(&[legacy], 1_800_000_000);
        let shown = (rows[0].ago.clone(), rows[0].files, rows[0].size.clone());
        assert_eq!(shown, (None, None, None));
        assert_eq!(rows[0].id, "old");
    }

    #[test]
    fn sizes_read_in_the_largest_unit() {
        assert_eq!(size_text(0), "0 B");
        assert_eq!(size_text(812), "812 B");
        assert_eq!(size_text(4 * 1024), "4 KB");
        assert_eq!(size_text(38 * 1024 * 1024 + 100), "38 MB");
        assert_eq!(size_text(2 * 1024 * 1024 * 1024), "2 GB");
    }

    #[test]
    fn dev_ls_reads_its_saved_sample() {
        let sample = "try              ready      /h/.cache/aval/dev/try\n\
                      work             incomplete /h/My Dir/work\n";
        let got = parse_dev_ls(sample);
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].name.as_str(), got[0].ready), ("try", true));
        assert_eq!(got[0].root, "/h/.cache/aval/dev/try");
        assert!(!got[1].ready);
        assert_eq!(got[1].root, "/h/My Dir/work");
        assert!(parse_dev_ls("no dev sandboxes (aval dev creates one)\n").is_empty());
        assert!(parse_dev_ls("").is_empty());
    }

    #[test]
    fn the_writes_build_their_arguments() {
        assert_eq!(restore("20261208-114200"), ["restore", "20261208-114200"]);
        assert_eq!(dev_ls(), ["dev", "ls"]);
        assert_eq!(dev_reset("try"), ["dev", "reset", "--name=try"]);
        let dash = dev_rm("-x");
        assert_eq!(
            dash,
            ["dev", "rm", "--name=-x"],
            "a dash name stays a value"
        );
    }
}
