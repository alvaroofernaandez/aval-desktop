//! Link hit-testing and click-to-open, without a window.

use std::io;

use aval_desktop::features::terminal::links::{
    Click, Ctx, Hit, Launch, MAX_READ, Route, hit_at, open, read_small, route,
};
use aval_desktop_core::terminal::select::{Cell, Line, Pos};

fn line(text: &str) -> Line {
    Line {
        cells: text.chars().map(|ch| Cell { ch, spacer: false }).collect(),
        wrapped: false,
    }
}

fn ctx() -> Ctx {
    Ctx {
        cwd: "/w/repo/crates".into(),
        root: "/w/repo".into(),
        home: None,
    }
}

#[derive(Default)]
struct Fake {
    ran: Vec<Vec<String>>,
    fail: bool,
}

impl Launch for Fake {
    fn run(&mut self, argv: &[String]) -> io::Result<()> {
        self.ran.push(argv.to_vec());
        if self.fail {
            Err(io::Error::from(io::ErrorKind::NotFound))
        } else {
            Ok(())
        }
    }
}

fn hit(text: &str, col: usize, exists: bool) -> Option<Hit> {
    let lines = vec![line("above"), line(text)];
    hit_at(&lines, Pos { line: 1, col }, &ctx(), |_| exists)
}

#[test]
fn a_cell_inside_a_link_hits_and_one_outside_does_not() {
    let text = "error at src/a.rs:12:3 here";
    assert!(hit(text, 9, true).is_some());
    assert!(hit(text, 0, true).is_none());
    assert!(hit(text, 24, true).is_none());
    let h = hit(text, 12, true).unwrap();
    assert_eq!((h.link.line, h.link.col), (12, Some(3)));
}

#[test]
fn click_on_missing_file_does_nothing() {
    let h = hit("see src/gone.rs:4", 6, false).unwrap();
    let mut fake = Fake::default();
    assert_eq!(open(&h, "code {path}", &mut fake), Click::Nothing);
    assert!(fake.ran.is_empty());
}

#[test]
fn cmd_click_runs_editor_command() {
    let h = hit("see src/a.rs:4:2", 6, true).unwrap();
    let mut fake = Fake::default();
    assert_eq!(
        open(&h, "code --goto {path}:{line}:{col}", &mut fake),
        Click::Opened
    );
    assert_eq!(
        fake.ran,
        vec![vec!["code", "--goto", "/w/repo/crates/src/a.rs:4:2"]]
    );
}

#[test]
fn a_failed_launch_is_reported() {
    let h = hit("src/a.rs:4", 2, true).unwrap();
    let mut fake = Fake {
        fail: true,
        ..Fake::default()
    };
    assert_eq!(open(&h, "nope {path}", &mut fake), Click::Failed);
}

#[cfg(unix)]
#[test]
fn the_process_launcher_starts_a_program_and_reports_one_that_is_missing() {
    use aval_desktop::features::terminal::links::Process;
    let mut run = Process::new();
    assert!(run.run(&["true".to_string()]).is_ok());
    assert!(run.run(&["/no/such/editor".to_string()]).is_err());
    assert!(run.run(&[]).is_err());
}

#[test]
fn a_link_to_a_diagram_doc_routes_to_the_panel() {
    let flow = || Some("# A\n\n```mermaid\nflowchart LR\nA --> B\n```\n".to_string());
    let doc = hit("see docs/arch.md:3", 6, true).unwrap();
    assert_eq!(
        route(&doc, |_| flow()),
        Route::Diagram("/w/repo/crates/docs/arch.md".into())
    );
    assert_eq!(route(&doc, |_| Some("# no diagram".into())), Route::Editor);
    assert_eq!(route(&doc, |_| None), Route::Editor, "unread: the editor");
    let code = hit("see src/a.rs:3", 6, true).unwrap();
    assert_eq!(route(&code, |_| flow()), Route::Editor);
    let gone = hit("see docs/gone.md:3", 6, false).unwrap();
    assert_eq!(route(&gone, |_| flow()), Route::Editor);
}

#[test]
fn a_click_reads_only_a_small_file() {
    let dir = tempfile::tempdir().unwrap();
    let (small, big) = (dir.path().join("a.md"), dir.path().join("b.md"));
    std::fs::write(&small, "# a").unwrap();
    std::fs::write(&big, "x".repeat(MAX_READ as usize + 1)).unwrap();
    assert_eq!(read_small(small.to_str().unwrap()).as_deref(), Some("# a"));
    let read = read_small(big.to_str().unwrap()).map(|t| t.len());
    assert_eq!(read, None, "too big to read");
    assert_eq!(read_small(dir.path().join("c.md").to_str().unwrap()), None);
}
