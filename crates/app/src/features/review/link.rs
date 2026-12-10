//! The review calls over the real client: the wire's strings become the model.

use aval_desktop_core::app_life::AgentState;
use aval_desktop_core::review::{Agent, Comment, File, Kind, Row, Side, Status, Target};
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::types::{
    self as wire, AgentState as Wire, Agents, ReviewAdd, ReviewDiff, ReviewEdit, ReviewFile,
    ReviewLs, ReviewRm, ReviewRow, ReviewSend,
};

use super::session::{Diff, Failure, Reply, ReviewCore};

pub struct Link {
    conn: Connection,
}

impl Link {
    pub fn new(conn: Connection) -> Self {
        Link { conn }
    }
}

/// A lost socket reads as "aval no responde"; a reply this client cannot read as `internal`.
fn failure(e: ClientError) -> Failure {
    let code = match e {
        ClientError::Core(e) => e.code.as_str().to_string(),
        ClientError::Io(_) => "peer".into(),
        ClientError::Protocol(_) => "internal".into(),
    };
    Failure { code }
}

/// `@`, `+`, `-`, space and `\`; any other row is dropped.
pub fn convert_row(row: &ReviewRow) -> Option<Row> {
    let kind = match row.kind.as_str() {
        "@" => Kind::Hunk,
        "+" => Kind::Add,
        "-" => Kind::Del,
        " " => Kind::Context,
        "\\" => Kind::NoNewline,
        _ => return None,
    };
    Some(Row {
        kind,
        old: row.old,
        new: row.new,
        text: row.text.clone(),
    })
}

fn convert_file(f: &ReviewFile) -> File {
    File {
        path: f.path.clone(),
        old_path: f.old_path.clone(),
        status: match f.status.as_str() {
            "A" => Status::Added,
            "D" => Status::Deleted,
            "R" => Status::Renamed,
            _ => Status::Modified,
        },
        binary: f.binary,
        untracked: f.untracked,
        add: f.add,
        del: f.del,
    }
}

fn convert_comment(c: wire::Comment) -> Comment {
    Comment {
        id: c.id,
        key: c.key,
        path: c.path,
        side: if c.side == "old" {
            Side::Old
        } else {
            Side::New
        },
        line: c.line,
        code: c.code,
        text: c.text,
    }
}

/// The agents a review can go to, labelled by their terminal.
pub fn agents(link: &mut Link) -> Reply<Vec<Agent>> {
    let list = link.conn.call(&Agents {}).map_err(failure)?;
    Ok(list
        .into_iter()
        .map(|a| Agent {
            label: a.terminal.clone(),
            terminal: a.terminal,
            // A state a newer core sends claims no work.
            state: match a.state {
                Wire::Working => AgentState::Working,
                Wire::Blocked => AgentState::Blocked,
                Wire::Done => AgentState::Done,
                Wire::Error => AgentState::Error,
                Wire::Idle | Wire::Unknown => AgentState::Idle,
            },
        })
        .collect())
}

impl ReviewCore for Link {
    fn diff(&mut self, cwd: &str) -> Reply<Diff> {
        let r = self
            .conn
            .call(&ReviewDiff {
                cwd: cwd.into(),
                path: None,
            })
            .map_err(failure)?;
        Ok(Diff {
            root: r.root,
            branch: r.branch,
            files: r.files.iter().map(convert_file).collect(),
        })
    }

    fn rows(&mut self, cwd: &str, path: &str) -> Reply<Vec<Row>> {
        let r = self
            .conn
            .call(&ReviewDiff {
                cwd: cwd.into(),
                path: Some(path.into()),
            })
            .map_err(failure)?;
        let file = r.files.iter().find(|f| f.path == path);
        Ok(file
            .map(|f| f.rows.iter().filter_map(convert_row).collect())
            .unwrap_or_default())
    }

    fn comments(&mut self, cwd: &str) -> Reply<Vec<Comment>> {
        let list = self
            .conn
            .call(&ReviewLs {
                cwd: cwd.into(),
                machine: None,
            })
            .map_err(failure)?;
        Ok(list.0.into_iter().map(convert_comment).collect())
    }

    fn add(&mut self, cwd: &str, target: &Target, text: &str) -> Reply<Comment> {
        self.conn
            .call(&ReviewAdd {
                cwd: cwd.into(),
                machine: None,
                path: target.path.clone(),
                side: target.side.as_str().into(),
                line: target.line,
                code: target.code.clone(),
                text: text.into(),
            })
            .map(convert_comment)
            .map_err(failure)
    }

    fn edit(&mut self, cwd: &str, id: &str, text: &str) -> Reply<Comment> {
        self.conn
            .call(&ReviewEdit {
                cwd: cwd.into(),
                machine: None,
                id: id.into(),
                text: text.into(),
            })
            .map(convert_comment)
            .map_err(failure)
    }

    fn remove(&mut self, cwd: &str, id: &str) -> Reply<()> {
        self.conn
            .call(&ReviewRm {
                cwd: cwd.into(),
                machine: None,
                id: id.into(),
            })
            .map(|_| ())
            .map_err(failure)
    }

    fn send(&mut self, cwd: &str, terminal: &str) -> Reply<u32> {
        self.conn
            .call(&ReviewSend {
                cwd: cwd.into(),
                terminal: Some(terminal.into()),
                ..ReviewSend::default()
            })
            .map(|r| r.sent)
            .map_err(failure)
    }
}
