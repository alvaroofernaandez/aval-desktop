use aval_desktop_core::terminal::links::{Found, Link, Roots, resolve, scan};

fn cells(text: &str) -> Vec<char> {
    text.chars().collect()
}

fn paths(text: &str) -> Vec<(String, u32, Option<u32>)> {
    scan(&cells(text))
        .into_iter()
        .map(|l| (l.path, l.line, l.col))
        .collect()
}

#[test]
fn scanner_finds_path_line_col() {
    let text = "  at crates/protocol/src/handshake.rs:88:5 failed";
    let links = scan(&cells(text));
    assert_eq!(
        links,
        vec![Link {
            start: 5,
            len: "crates/protocol/src/handshake.rs:88:5".chars().count(),
            path: "crates/protocol/src/handshake.rs".into(),
            line: 88,
            col: Some(5),
        }]
    );
}

#[test]
fn scanner_finds_a_line_without_a_column() {
    assert_eq!(
        paths("see src/main.rs:12: error"),
        vec![("src/main.rs".into(), 12, None)]
    );
}

#[test]
fn scanner_finds_several_links_in_a_row() {
    assert_eq!(
        paths("a/b.rs:1 and ~/c/d.toml:2:3"),
        vec![
            ("a/b.rs".into(), 1, None),
            ("~/c/d.toml".into(), 2, Some(3))
        ]
    );
}

#[test]
fn scanner_ignores_urls() {
    assert!(paths("open https://example.com/a/b.rs:12 now").is_empty());
    assert!(paths("http://localhost:8080/x").is_empty());
}

#[test]
fn scanner_strips_trailing_punctuation() {
    let text = "(src/a.rs:12), then src/b.rs:7:2; and src/c.rs:9.";
    assert_eq!(
        paths(text),
        vec![
            ("src/a.rs".into(), 12, None),
            ("src/b.rs".into(), 7, Some(2)),
            ("src/c.rs".into(), 9, None),
        ]
    );
    let first = &scan(&cells(text))[0];
    assert_eq!(first.start, 1);
    assert_eq!(first.len, "src/a.rs:12".len());
}

#[test]
fn scanner_wants_a_slash_or_an_extension_and_a_line() {
    assert!(paths("at 12:30 today").is_empty());
    assert!(paths("src/a.rs without a line").is_empty());
    assert!(paths("word:5").is_empty());
    assert!(paths("src/a.rs:0").is_empty());
    assert_eq!(paths("Makefile:3"), Vec::new());
    assert_eq!(paths("lib/x:4"), vec![("lib/x".into(), 4, None)]);
}

fn roots() -> Roots<'static> {
    Roots {
        cwd: "/w/repo/crates",
        root: "/w/repo",
        home: Some("/home/me"),
    }
}

#[test]
fn a_relative_path_resolves_against_the_cwd_then_the_root() {
    let only_root = |p: &str| p == "/w/repo/src/a.rs";
    assert_eq!(
        resolve("src/a.rs", &roots(), only_root),
        Found::At("/w/repo/src/a.rs".into())
    );
    let both = |p: &str| p == "/w/repo/src/a.rs" || p == "/w/repo/crates/src/a.rs";
    assert_eq!(
        resolve("./src/a.rs", &roots(), both),
        Found::At("/w/repo/crates/src/a.rs".into())
    );
}

#[test]
fn absolute_and_home_paths_resolve_as_they_are() {
    let any = |_: &str| true;
    assert_eq!(
        resolve("/etc/hosts", &roots(), any),
        Found::At("/etc/hosts".into())
    );
    assert_eq!(
        resolve("~/x/y.rs", &roots(), any),
        Found::At("/home/me/x/y.rs".into())
    );
}

#[test]
fn a_path_that_is_nowhere_is_missing() {
    assert_eq!(resolve("src/a.rs", &roots(), |_| false), Found::Missing);
    let no_home = Roots {
        home: None,
        ..roots()
    };
    assert_eq!(resolve("~/x.rs", &no_home, |_| true), Found::Missing);
}
