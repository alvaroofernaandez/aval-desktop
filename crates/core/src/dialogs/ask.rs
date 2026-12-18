//! What an agent asks through core (`ui.shown`) or ACP, as the #36 docked
//! card shows it, and the answer that goes back. Each ask maps its buttons
//! onto the card's three roles: `Once` primary, `Always` secondary, `Deny`
//! outlined.
//!
//! A secret ask holds the name only: the value is typed into an app-owned
//! terminal that runs `aval secrets set`, and the answer says whether it was
//! saved.

use serde_json::{Map, Value, json};

use crate::decisions::{AnswerButton, CardView, Choice, Face};
use crate::i18n::{t, t_with};

/// What goes back to the agent.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// `ui.answer`.
    Ui { id: String, rev: u64, answer: Value },
    /// The `session/request_permission` response (#39 owns the wire).
    Acp(AcpReply),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AcpReply {
    Selected(String),
    Cancelled,
}

/// ACP's permission option kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
}

impl PermKind {
    fn choice(self) -> Choice {
        match self {
            PermKind::AllowOnce => Choice::Once,
            PermKind::AllowAlways => Choice::Always,
            PermKind::RejectOnce | PermKind::RejectAlways => Choice::Deny,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermOption {
    pub id: String,
    pub kind: PermKind,
}

/// What a button press asks the caller to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    Send(Reply),
    /// Run `aval secrets set NAME` in an app-owned terminal.
    SaveSecret,
    /// Run `aval secrets gen NAME --length 32`.
    GenerateSecret,
    /// Close the card; nothing goes back.
    Dismiss,
    /// Show or hide the payload of an unknown kind.
    Details,
}

/// What became of an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// `bad_request`: answered elsewhere first.
    Taken,
    /// `stale`: the question changed.
    Stale,
    /// `not_found`: the panel is gone.
    Gone,
    /// Core could not be reached.
    Offline,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Text(String),
    Bool(bool),
    Choice {
        options: Vec<String>,
        picked: Option<usize>,
    },
}

impl Input {
    fn value(&self) -> Value {
        match self {
            Input::Text(text) => json!(text),
            Input::Bool(on) => json!(on),
            Input::Choice { options, picked } => picked
                .and_then(|i| options.get(i))
                .map_or(Value::Null, |o| json!(o)),
        }
    }

    fn same_type(&self, other: &Input) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub label: String,
    pub input: Input,
}

#[derive(Clone, Debug)]
enum Body {
    Form(Vec<Field>),
    Secret {
        name: String,
        env: String,
        generate: bool,
    },
    Permission(Vec<PermOption>),
    Unknown {
        details: String,
        open: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Open,
    Sent(Choice),
    Receipt(Choice),
    Cancelled,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Ask {
    id: String,
    rev: u64,
    agent: String,
    headline: String,
    why: Option<String>,
    tool: Option<String>,
    body: Body,
    state: State,
    /// The question changed under the person's answer.
    changed: bool,
    offline: bool,
    since: u64,
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

/// `[{name, label?, type: text|bool|choice, options?}]`; `None` when it is not that.
fn fields(payload: &Value) -> Option<Vec<Field>> {
    let list = payload.get("fields")?.as_array()?;
    list.iter()
        .map(|f| {
            let name = text(f, "name")?;
            let input = match f.get("type")?.as_str()? {
                "text" => Input::Text(String::new()),
                "bool" => Input::Bool(false),
                "choice" => Input::Choice {
                    options: f
                        .get("options")?
                        .as_array()?
                        .iter()
                        .map(|o| o.as_str().map(str::to_string))
                        .collect::<Option<_>>()?,
                    picked: None,
                },
                _ => return None,
            };
            let label = text(f, "label").unwrap_or_else(|| name.clone());
            Some(Field { name, label, input })
        })
        .collect()
}

/// A short, one-line view of a payload for "Ver detalles".
fn details(payload: &Value) -> String {
    let mut s = payload.to_string();
    if let Some((cut, _)) = s.char_indices().nth(240) {
        s.truncate(cut);
        s.push('…');
    }
    s
}

impl Ask {
    /// The ask of a `ui.shown` or `ui.ls` panel; `agent` names who is shown asking.
    /// A kind or payload this app does not know becomes the fallback card.
    pub fn shown(id: &str, rev: u64, kind: &str, payload: &Value, agent: &str, now: u64) -> Ask {
        let title = text(payload, "title");
        let unknown = || Body::Unknown {
            details: details(payload),
            open: false,
        };
        let (headline, body) = match kind {
            "form" => match fields(payload) {
                Some(fields) => (title, Body::Form(fields)),
                None => (title, unknown()),
            },
            "secret" => match text(payload, "name") {
                Some(name) => {
                    let env = text(payload, "env").unwrap_or_else(|| "dev".into());
                    let headline = t_with(
                        "dialogs.ask.secret.title",
                        &[("name", &name), ("env", &env)],
                    );
                    let generate = payload.get("gen").and_then(Value::as_bool) == Some(true);
                    (
                        Some(headline),
                        Body::Secret {
                            name,
                            env,
                            generate,
                        },
                    )
                }
                None => (title, unknown()),
            },
            _ => (title, unknown()),
        };
        Ask {
            id: id.into(),
            rev,
            agent: agent.into(),
            headline: headline.unwrap_or_else(|| t_with("decisions.waiting", &[("agent", agent)])),
            why: text(payload, "why"),
            tool: None,
            body,
            state: State::Open,
            changed: false,
            offline: false,
            since: now,
        }
    }

    /// An ACP `session/request_permission`: the content of the card.
    pub fn permission(
        agent: &str,
        title: &str,
        why: Option<&str>,
        tool: Option<&str>,
        options: Vec<PermOption>,
        now: u64,
    ) -> Ask {
        Ask {
            id: String::new(),
            rev: 0,
            agent: agent.into(),
            headline: title.into(),
            why: why.map(|w| t_with("dialogs.ask.permission.why", &[("why", w)])),
            tool: tool.map(str::to_string),
            body: Body::Permission(options),
            state: State::Open,
            changed: false,
            offline: false,
            since: now,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    pub fn fields(&self) -> &[Field] {
        match &self.body {
            Body::Form(fields) => fields,
            _ => &[],
        }
    }

    /// Still on screen: pending, sent or a receipt.
    pub fn shown_now(&self) -> bool {
        !matches!(self.state, State::Gone)
    }

    /// Waiting for the person.
    pub fn pending(&self) -> bool {
        matches!(self.state, State::Open)
    }

    /// `ui.shown` again with a newer revision: the new payload, with what was
    /// typed in fields that still exist with the same type.
    pub fn shown_again(&mut self, rev: u64, payload: &Value) {
        if rev <= self.rev {
            return;
        }
        let kind = match self.body {
            Body::Form(_) => "form",
            Body::Secret { .. } => "secret",
            _ => "",
        };
        let old = self.fields().to_vec();
        let mut next = Ask::shown(&self.id, rev, kind, payload, &self.agent, self.since);
        if let Body::Form(fields) = &mut next.body {
            for f in fields.iter_mut() {
                if let Some(o) = old
                    .iter()
                    .find(|o| o.name == f.name && o.input.same_type(&f.input))
                {
                    f.input = o.input.clone();
                }
            }
        }
        next.changed = true;
        *self = next;
    }

    fn field(&mut self, name: &str) -> Option<&mut Input> {
        if self.state != State::Open {
            return None;
        }
        match &mut self.body {
            Body::Form(fields) => fields
                .iter_mut()
                .find(|f| f.name == name)
                .map(|f| &mut f.input),
            _ => None,
        }
    }

    pub fn set_text(&mut self, name: &str, value: &str) {
        if let Some(Input::Text(text)) = self.field(name) {
            *text = value.into();
        }
    }

    pub fn toggle(&mut self, name: &str) {
        if let Some(Input::Bool(on)) = self.field(name) {
            *on = !*on;
        }
    }

    pub fn pick(&mut self, name: &str, option: usize) {
        if let Some(Input::Choice { options, picked }) = self.field(name)
            && option < options.len()
        {
            *picked = Some(option);
        }
    }

    fn ui(&self, answer: Value) -> Reply {
        Reply::Ui {
            id: self.id.clone(),
            rev: self.rev,
            answer,
        }
    }

    /// A press on the button of role `choice`; none when that button is not there.
    pub fn press(&mut self, choice: Choice) -> Option<Press> {
        if self.state != State::Open || self.offline {
            return None;
        }
        let press = match (&mut self.body, choice) {
            (Body::Form(fields), Choice::Once) => {
                let answer: Map<String, Value> = fields
                    .iter()
                    .map(|f| (f.name.clone(), f.input.value()))
                    .collect();
                Press::Send(self.ui(Value::Object(answer)))
            }
            (Body::Form(_), Choice::Deny) => {
                self.state = State::Gone;
                return Some(Press::Dismiss);
            }
            (Body::Secret { .. }, Choice::Once) => return Some(Press::SaveSecret),
            (Body::Secret { generate: true, .. }, Choice::Always) => {
                return Some(Press::GenerateSecret);
            }
            (Body::Secret { .. }, Choice::Deny) => {
                let reply = self.secret_done(false)?;
                return Some(Press::Send(reply));
            }
            (Body::Permission(options), _) => {
                let option = options.iter().find(|o| o.kind.choice() == choice)?;
                Press::Send(Reply::Acp(AcpReply::Selected(option.id.clone())))
            }
            (Body::Unknown { open, .. }, Choice::Always) => {
                *open = !*open;
                return Some(Press::Details);
            }
            (Body::Unknown { .. }, Choice::Deny) => {
                self.state = State::Receipt(Choice::Deny);
                return Some(Press::Dismiss);
            }
            _ => return None,
        };
        self.state = State::Sent(choice);
        Some(press)
    }

    /// Esc: a permission is `cancelled`; any other ask presses its `Deny` role.
    pub fn escape(&mut self) -> Option<Press> {
        if let (Body::Permission(_), State::Open) = (&self.body, self.state) {
            self.state = State::Cancelled;
            return Some(Press::Send(Reply::Acp(AcpReply::Cancelled)));
        }
        self.press(Choice::Deny)
    }

    /// The command a secret press runs in an app-owned terminal; none for any
    /// other press or ask.
    /// `set` reads the value from the terminal with echo off; the name goes as
    /// `$1`, never through the shell's parser.
    pub fn secret_command(&self, press: Press) -> Option<Vec<String>> {
        let Body::Secret { name, .. } = &self.body else {
            return None;
        };
        let argv: &[&str] = match press {
            Press::SaveSecret => &["sh", "-c", "stty -echo; exec aval secrets set \"$1\"", "sh"],
            Press::GenerateSecret => &["aval", "secrets", "gen"],
            _ => return None,
        };
        let mut argv: Vec<String> = argv.iter().map(|a| a.to_string()).collect();
        argv.push(name.clone());
        if press == Press::GenerateSecret {
            argv.extend(["--length".into(), "32".into()]);
        }
        Some(argv)
    }

    /// The secret's terminal ended: the answer carries the name and whether it
    /// was saved, never a value.
    pub fn secret_done(&mut self, saved: bool) -> Option<Reply> {
        let Body::Secret { name, .. } = &self.body else {
            return None;
        };
        let reply = self.ui(json!({"name": name, "saved": saved}));
        self.state = if saved {
            State::Sent(Choice::Once)
        } else {
            State::Sent(Choice::Deny)
        };
        Some(reply)
    }

    /// What became of the answer that went out.
    pub fn outcome(&mut self, outcome: Outcome) {
        self.offline = outcome == Outcome::Offline;
        let sent = match self.state {
            State::Sent(choice) => choice,
            State::Open if outcome == Outcome::Gone => Choice::Deny,
            _ => return,
        };
        self.state = match outcome {
            Outcome::Done | Outcome::Taken => match (&self.body, sent) {
                // "Ahora no" leaves no receipt.
                (Body::Secret { .. }, Choice::Deny) => State::Gone,
                _ => State::Receipt(sent),
            },
            Outcome::Stale => {
                self.changed = true;
                State::Open
            }
            Outcome::Offline => State::Open,
            Outcome::Gone => State::Gone,
        };
    }

    /// Core went away or came back while the card is open.
    pub fn set_connected(&mut self, connected: bool) {
        self.offline = !connected;
    }

    /// The `desktop.log` line: the kind and the outcome, nothing the person typed.
    pub fn log_line(&self) -> String {
        let kind = match self.body {
            Body::Form(_) => "form",
            Body::Secret { .. } => "secret",
            Body::Permission(_) => "permission",
            Body::Unknown { .. } => "unknown",
        };
        let outcome = match (&self.body, self.state) {
            (_, State::Open) => "open",
            (_, State::Cancelled) => "cancelled",
            (_, State::Gone) => "closed",
            (Body::Form(_), _) => "sent",
            (Body::Secret { .. }, State::Sent(c) | State::Receipt(c)) if c != Choice::Deny => {
                "saved"
            }
            (_, State::Sent(Choice::Deny) | State::Receipt(Choice::Deny)) => "deny",
            _ => "allow",
        };
        format!("ask kind={kind} outcome={outcome}")
    }

    fn buttons(&self) -> Vec<(Choice, String)> {
        let roles: Vec<(Choice, &str)> = match &self.body {
            Body::Form(_) => vec![
                (Choice::Deny, "dialogs.ask.cancel"),
                (Choice::Once, "dialogs.ask.send"),
            ],
            Body::Secret { generate, .. } => {
                let mut b = vec![(Choice::Deny, "dialogs.ask.secret.later")];
                if *generate {
                    b.push((Choice::Always, "dialogs.ask.secret.generate"));
                }
                b.push((Choice::Once, "dialogs.ask.secret.save"));
                b
            }
            Body::Permission(options) => [
                (Choice::Deny, "dialogs.ask.deny"),
                (Choice::Always, "dialogs.ask.permission.always"),
                (Choice::Once, "dialogs.ask.permission.allow"),
            ]
            .into_iter()
            .filter(|(c, _)| options.iter().any(|o| o.kind.choice() == *c))
            .collect(),
            Body::Unknown { .. } => vec![
                (Choice::Deny, "dialogs.ask.deny"),
                (Choice::Always, "dialogs.ask.details"),
            ],
        };
        roles.into_iter().map(|(c, key)| (c, t(key))).collect()
    }

    fn receipt(&self, choice: Choice) -> (String, Option<String>) {
        let key = match (&self.body, choice) {
            (Body::Secret { name, env, .. }, _) => {
                return (
                    t_with("dialogs.ask.secret.saved", &[("name", name)]),
                    Some(t_with("dialogs.ask.secret.hidden", &[("env", env)])),
                );
            }
            (Body::Form(_), _) => "dialogs.ask.receipt.sent",
            (_, Choice::Once) => "dialogs.ask.receipt.allow",
            (_, Choice::Always) => "dialogs.ask.receipt.always",
            (_, Choice::Deny) => "dialogs.ask.receipt.deny",
        };
        (t(key), self.tool.clone())
    }

    /// What the docked card shows now. `offline` is the link's state.
    pub fn card_view(&self, now: u64, offline: bool) -> CardView {
        let offline = offline || self.offline;
        let pending = matches!(self.state, State::Open | State::Sent(_));
        let (face, line, tool) = match self.state {
            State::Receipt(choice) => {
                let (line, tool) = self.receipt(choice);
                (
                    Face::Receipt {
                        ok: choice != Choice::Deny,
                    },
                    Some(line),
                    tool,
                )
            }
            State::Cancelled | State::Gone => (
                Face::Receipt { ok: false },
                Some(t("dialogs.ask.receipt.deny")),
                self.tool.clone(),
            ),
            _ => {
                let tool = match &self.body {
                    Body::Unknown {
                        details,
                        open: true,
                    } => Some(details.clone()),
                    _ => self.tool.clone(),
                };
                let line = self.changed.then(|| t("dialogs.ask.stale"));
                (Face::Pending, line, tool)
            }
        };
        let buttons = if pending {
            let enabled = self.state == State::Open && !offline;
            self.buttons()
                .into_iter()
                .map(|(choice, label)| AnswerButton {
                    choice,
                    label,
                    enabled,
                    tip: None,
                })
                .collect()
        } else {
            Vec::new()
        };
        let guards = matches!(self.body, Body::Permission(_) | Body::Unknown { .. });
        let minutes = now.saturating_sub(self.since) / 60;
        CardView {
            face,
            agent: self.agent.clone(),
            led: t("decisions.led"),
            age: t_with("decisions.age", &[("n", &minutes.to_string())]),
            headline: self.headline.clone(),
            why: self.why.clone(),
            tool,
            risk: None,
            line,
            status: (pending && offline).then(|| t("dialogs.ask.reconnecting")),
            buttons,
            focus: (pending && guards).then_some(Choice::Deny),
            note: matches!(self.body, Body::Secret { .. }).then(|| t("dialogs.ask.secret.note")),
            tool_label: matches!(self.body, Body::Permission(_))
                .then(|| t("dialogs.ask.permission.does")),
        }
    }
}
