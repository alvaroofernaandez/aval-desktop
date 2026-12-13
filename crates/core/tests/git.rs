//! The git panel rules (#19): what the parsers read from git's output.

use aval_desktop_core::git::{Change, Letter, parse_status};
use std::collections::HashMap;

#[test]
fn parses_status_v2_branch_and_files() {
    let out = "# branch.oid abc\x00# branch.head feat/review-pane\x00# branch.upstream origin/feat/review-pane\x00# branch.ab +2 -0\x00\
1 A. N... 000000 100644 100644 0 abc README.md\x00\
1 .M N... 100644 100644 100644 abc abc src/main.rs\x00\
1 MD N... 100644 100644 000000 abc abc gone.txt\x00\
2 R. N... 100644 100644 100644 abc abc R100 new.rs\x00old.rs\x00\
? notes.txt\x00";
    let status = parse_status(out);
    assert_eq!(status.branch.as_deref(), Some("feat/review-pane"));
    assert_eq!(status.ahead, 2);
    let want = |path: &str, index, worktree, untracked| Change {
        path: path.into(),
        index,
        worktree,
        untracked,
    };
    assert_eq!(
        status.files,
        vec![
            want("README.md", Some(Letter::Added), None, false),
            want("src/main.rs", None, Some(Letter::Modified), false),
            want(
                "gone.txt",
                Some(Letter::Modified),
                Some(Letter::Deleted),
                false
            ),
            want("new.rs", Some(Letter::Renamed), None, false),
            want("notes.txt", None, Some(Letter::Added), true),
        ]
    );
}

use aval_desktop_core::git::{Count, NotReady, Totals, parse_numstat, preview_totals, ready};

const CACHED: &str = "112\t0\tREADME.md\x00\
30\t5\tsrc/lib.rs\x00\
3\t3\t\x00old.rs\x00new.rs\x00";

#[test]
fn parses_numstat_by_path_with_renames_and_binaries() {
    let counts = parse_numstat(&format!("{CACHED}-\t-\timg.png\x00"));
    assert_eq!(counts["README.md"], Count { add: 112, del: 0 });
    assert_eq!(counts["new.rs"], Count { add: 3, del: 3 });
    assert_eq!(counts["img.png"], Count::default());
    assert_eq!(counts.len(), 4);
}

#[test]
fn preview_totals_match_cached_numstat() {
    let out = "100\t0\ta\x0030\t5\tb\x0015\t3\tc\x00";
    assert_eq!(
        preview_totals(out),
        Totals {
            files: 3,
            add: 145,
            del: 8
        }
    );
}

#[test]
fn commit_needs_message_and_staged_file() {
    assert_eq!(ready("", 2), Err(NotReady::NoMessage));
    assert_eq!(ready("  \n", 2), Err(NotReady::NoMessage));
    assert_eq!(ready("fix", 0), Err(NotReady::NoStaged));
    assert_eq!(ready("fix", 1), Ok(()));
}

use aval_desktop_core::git::{Row, Sections, sections};

#[test]
fn sections_split_staged_from_unstaged_with_counts() {
    let status = parse_status(
        "# branch.head main\x00\
1 A. N... 000000 100644 100644 0 abc docs/README.md\x00\
1 MM N... 100644 100644 100644 abc abc src/main.rs\x00\
? notes.txt\x00",
    );
    let staged = parse_numstat("112\t0\tdocs/README.md\x004\t1\tsrc/main.rs\x00");
    let unstaged = parse_numstat("2\t2\tsrc/main.rs\x00");
    let Sections { staged, unstaged } = sections(&status, &staged, &unstaged);
    let paths = |rows: &[Row]| rows.iter().map(|r| r.path.clone()).collect::<Vec<_>>();
    assert_eq!(paths(&staged), ["docs/README.md", "src/main.rs"]);
    assert_eq!(paths(&unstaged), ["src/main.rs", "notes.txt"]);
    let readme = &staged[0];
    assert_eq!(
        (readme.name.as_str(), readme.folder.as_str()),
        ("README.md", "docs")
    );
    assert_eq!(readme.letter, Letter::Added);
    assert_eq!(readme.delta(), "+112 \u{2212}0");
    assert_eq!(unstaged[1].letter, Letter::Added);
    assert_eq!(unstaged[1].delta(), "+0 \u{2212}0");
}

use aval_desktop_core::git::header;

#[test]
fn header_names_files_branch_and_commits_ahead() {
    let status = parse_status(
        "# branch.head feat/review-pane\x00# branch.ab +2 -0\x00\
1 A. N... 0 0 0 0 abc a\x00? b\x00",
    );
    assert_eq!(
        header(&status),
        "Cambios · 2 archivos · feat/review-pane · 2 por delante"
    );
    let one = parse_status("# branch.head main\x00? b\x00");
    assert_eq!(header(&one), "Cambios · 1 archivo · main");
    let detached = parse_status("# branch.head (detached)\x00");
    assert_eq!(header(&detached), "Cambios · 0 archivos · sin rama");
}

use aval_desktop_core::git::{Side, step};

#[test]
fn rows_list_staged_before_unstaged_and_step_stays_inside() {
    let status = parse_status(
        "# branch.head main\x00\
1 MM N... 100644 100644 100644 abc abc a.rs\x00? b.txt\x00",
    );
    let sections = sections(&status, &HashMap::new(), &HashMap::new());
    let rows: Vec<_> = sections
        .rows()
        .iter()
        .map(|(s, r)| (*s, r.path.clone()))
        .collect();
    assert_eq!(
        rows,
        [
            (Side::Staged, "a.rs".to_string()),
            (Side::Unstaged, "a.rs".to_string()),
            (Side::Unstaged, "b.txt".to_string()),
        ]
    );
    assert_eq!(step(3, 0, 1), 1);
    assert_eq!(step(3, 2, 1), 2, "stops at the last row");
    assert_eq!(step(3, 0, -1), 0, "stops at the first row");
    assert_eq!(step(0, 0, 1), 0, "an empty list has no row to move to");
}

#[test]
fn the_disabled_button_says_why() {
    assert_eq!(
        NotReady::NoMessage.reason(),
        "Escribe un mensaje para el commit"
    );
    assert_eq!(NotReady::NoStaged.reason(), "Prepara al menos un archivo");
}
