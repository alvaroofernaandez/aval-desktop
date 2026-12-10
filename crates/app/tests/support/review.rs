//! The Review board's scene: `crates/protocol/src/link.rs` with three blocks,
//! two comments and `core-link` working.

use aval_desktop::features::review::session::{Diff, Failure, Reply, ReviewCore, Session};
use aval_desktop_core::app_life::AgentState;
use aval_desktop_core::review::{Agent, Comment, File, Kind, Row, Side, Status, Target};

pub struct BoardCore;

fn file(path: &str, status: Status, untracked: bool, add: u32, del: u32) -> File {
    File {
        path: path.into(),
        old_path: None,
        status,
        binary: false,
        untracked,
        add,
        del,
    }
}

fn row(kind: Kind, old: u32, new: u32, text: &str) -> Row {
    Row {
        kind,
        old,
        new,
        text: text.into(),
    }
}

fn comment(id: &str, line: u32, code: &str, text: &str) -> Comment {
    Comment {
        id: id.into(),
        key: format!("crates/protocol/src/link.rs:new:{line}"),
        path: "crates/protocol/src/link.rs".into(),
        side: Side::New,
        line,
        code: code.into(),
        text: text.into(),
    }
}

fn refused<T>() -> Reply<T> {
    Err(Failure {
        code: "internal".into(),
    })
}

impl ReviewCore for BoardCore {
    fn diff(&mut self, _: &str) -> Reply<Diff> {
        Ok(Diff {
            root: "/w".into(),
            branch: "main".into(),
            files: vec![
                file(
                    "crates/protocol/src/backoff.rs",
                    Status::Added,
                    false,
                    64,
                    0,
                ),
                file(
                    "crates/protocol/src/link.rs",
                    Status::Modified,
                    false,
                    18,
                    4,
                ),
                file("crates/app/src/core_link.rs", Status::Modified, false, 6, 2),
                file("notes/backoff.md", Status::Added, true, 0, 0),
            ],
        })
    }

    fn rows(&mut self, _: &str, _: &str) -> Reply<Vec<Row>> {
        let (c, a, d, h) = (Kind::Context, Kind::Add, Kind::Del, Kind::Hunk);
        Ok(vec![
            row(h, 0, 0, "@@ -13,4 +13,6 @@ use std::time::Duration;"),
            row(c, 13, 13, "use crate::rpc::{Request, Response};"),
            row(a, 0, 14, "use crate::backoff::Backoff;"),
            row(a, 0, 15, "use crate::clock::Clock;"),
            row(c, 14, 16, ""),
            row(c, 15, 17, "pub struct Link {"),
            row(h, 0, 0, "@@ -40,8 +42,13 @@ impl Link"),
            row(c, 40, 42, "    pub async fn run(&mut self) -> Result<()> {"),
            row(c, 41, 43, "        loop {"),
            row(c, 42, 44, "            match self.read_frame().await {"),
            row(
                c,
                43,
                45,
                "                Ok(frame) => self.dispatch(frame)?,",
            ),
            row(
                d,
                44,
                0,
                "                Err(_) => return self.reconnect().await,",
            ),
            row(a, 0, 46, "                Err(e) if e.is_disconnect() => {"),
            row(
                a,
                0,
                47,
                "                    let wait = self.backoff.next();",
            ),
            row(
                a,
                0,
                48,
                "                    self.clock.sleep(wait).await;",
            ),
            row(a, 0, 49, "                    self.connect().await?;"),
            row(a, 0, 50, "                    self.backoff.reset();"),
            row(a, 0, 51, "                }"),
            row(a, 0, 52, "                Err(e) => return Err(e.into()),"),
            row(c, 45, 53, "            }"),
            row(h, 0, 0, "@@ -88,7 +104,7 @@ fn handshake"),
            row(
                c,
                88,
                104,
                "    fn handshake(&mut self) -> Result<Version> {",
            ),
        ])
    }

    fn comments(&mut self, _: &str) -> Reply<Vec<Comment>> {
        Ok(vec![
            comment(
                "c1",
                47,
                "let wait = self.backoff.next();",
                "Registra la espera en el nivel debug.",
            ),
            comment(
                "c2",
                50,
                "self.backoff.reset();",
                "Reinicia cuando el handshake salga bien, no al conectar.",
            ),
        ])
    }

    fn add(&mut self, _: &str, _: &Target, _: &str) -> Reply<Comment> {
        refused()
    }

    fn edit(&mut self, _: &str, _: &str, _: &str) -> Reply<Comment> {
        refused()
    }

    fn remove(&mut self, _: &str, _: &str) -> Reply<()> {
        refused()
    }

    fn send(&mut self, _: &str, _: &str) -> Reply<u32> {
        refused()
    }
}

/// The board's state: block 1 accepted, block 3 rejected, the line 50 box open.
pub fn board_session() -> Session<BoardCore> {
    let mut s = Session::new(BoardCore, "/w".into());
    s.open();
    s.select("crates/protocol/src/link.rs");
    s.set_cursor(1);
    s.accept();
    s.set_cursor(21);
    s.reject();
    s.set_cursor(16);
    s.comment();
    s.set_agents(vec![Agent {
        terminal: "core-link".into(),
        label: "core-link".into(),
        state: AgentState::Working,
    }]);
    s
}
