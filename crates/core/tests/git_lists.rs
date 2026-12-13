//! Branches and history of the git panel (#19): what git prints, as rows.

use aval_desktop_core::git::{Branch, Entry, ago, parse_branches, parse_log};

#[test]
fn parses_the_local_branches_and_marks_the_current_one() {
    let out = "  feat/review-pane\n* main\n  fix/x\n";
    let want = |name: &str, current| Branch {
        name: name.into(),
        current,
    };
    assert_eq!(
        parse_branches(out),
        [
            want("feat/review-pane", false),
            want("main", true),
            want("fix/x", false)
        ]
    );
    assert_eq!(
        parse_branches("* (HEAD detached at abc1234)\n  main\n"),
        [want("main", false)]
    );
    assert_eq!(parse_branches(""), []);
}

#[test]
fn parses_the_log_lines_and_keeps_a_subject_with_separators() {
    let out = "h1\x1fAna\x1f1700000000\x1ffeat: one\nh2\x1fLuis\x1f1699999000\x1ffix: a\x1fb\n";
    assert_eq!(
        parse_log(out),
        [
            Entry {
                hash: "h1".into(),
                author: "Ana".into(),
                at: 1_700_000_000,
                subject: "feat: one".into()
            },
            Entry {
                hash: "h2".into(),
                author: "Luis".into(),
                at: 1_699_999_000,
                subject: "fix: a\x1fb".into()
            },
        ]
    );
}

#[test]
fn ago_reads_in_the_largest_whole_unit() {
    let now = 100_000_000;
    for (secs, text) in [
        (5, "hace un momento"),
        (59, "hace un momento"),
        (120, "hace 2 min"),
        (3 * 3600, "hace 3 h"),
        (4 * 86_400, "hace 4 d"),
        (15 * 86_400, "hace 2 sem"),
        (150 * 86_400, "hace 5 meses"),
    ] {
        assert_eq!(ago(now, now - secs), text, "{secs} s");
    }
    assert_eq!(
        ago(now, now + 30),
        "hace un momento",
        "a clock a little behind"
    );
}
