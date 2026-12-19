//! "Agente y modelo" and the mode list: what a picker shows and what Enter on a row means.

use crate::i18n::t;

/// An agent `aval acp -- <id>` can run. Hypothesis: the list is this catalogue, because
/// Settings (#32) holds no agent list yet.
pub struct Agent {
    pub id: &'static str,
    pub vendor: &'static str,
    pub name: &'static str,
}

pub const AGENTS: [Agent; 4] = [
    Agent {
        id: "claude",
        vendor: "Anthropic",
        name: "Claude Code",
    },
    Agent {
        id: "codex",
        vendor: "OpenAI",
        name: "Codex",
    },
    Agent {
        id: "gemini",
        vendor: "Google",
        name: "Gemini CLI",
    },
    Agent {
        id: "opencode",
        vendor: "",
        name: "OpenCode",
    },
];

pub fn find(id: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|a| a.id == id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Agent,
    Mode,
}

pub struct Row {
    /// The group header drawn above the row; empty for none.
    pub group: String,
    pub label: String,
    /// The agent id or the mode id.
    pub value: String,
    pub checked: bool,
}

pub struct Picker {
    pub kind: Kind,
    pub rows: Vec<Row>,
    pub selected: usize,
}

impl Picker {
    /// The agent picker ends with the "Añade o quita agentes en Ajustes" row.
    pub fn footer(&self) -> bool {
        self.kind == Kind::Agent
    }

    pub fn len(&self) -> usize {
        self.rows.len() + usize::from(self.footer())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub fn agents(current: &str) -> Picker {
    let rows: Vec<Row> = AGENTS
        .iter()
        .map(|a| Row {
            group: match a.vendor {
                "" => a.name.to_string(),
                v => format!("{v} · {}", a.name),
            },
            label: t("composer.picker.default_model"),
            value: a.id.to_string(),
            checked: a.id == current,
        })
        .collect();
    let selected = rows.iter().position(|r| r.checked).unwrap_or(0);
    Picker {
        kind: Kind::Agent,
        rows,
        selected,
    }
}

pub fn modes(available: &[(String, String)], current: Option<&str>) -> Picker {
    let rows: Vec<Row> = available
        .iter()
        .map(|(id, name)| Row {
            group: String::new(),
            label: name.clone(),
            value: id.clone(),
            checked: Some(id.as_str()) == current,
        })
        .collect();
    let selected = rows.iter().position(|r| r.checked).unwrap_or(0);
    Picker {
        kind: Kind::Mode,
        rows,
        selected,
    }
}
