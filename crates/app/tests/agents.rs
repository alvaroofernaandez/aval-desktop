use aval_desktop::features::agents::link::Tracker;
use aval_desktop_core::agents::{Group, Roster};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::types::AgentInfo;
use serde_json::json;

/// Epoch seconds of 2026-12-10T10:00:00Z.
const T0: u64 = 1_796_896_800;

fn infos() -> Vec<AgentInfo> {
    serde_json::from_value(json!([
        {"terminal": "t1", "state": "blocked", "since": "2026-12-10T09:52:00Z",
         "spend_usd": 0.71, "kind": "permission", "msg": "Quiere editar src/theme.rs", "tool": "Edit"},
        {"terminal": "t2", "state": "working", "since": "2026-12-10T09:48:00Z", "spend_usd": 1.24},
        {"terminal": "t3", "state": "idle", "since": "2026-12-10T08:00:00Z"}
    ]))
    .unwrap()
}

fn event(v: serde_json::Value) -> Event {
    serde_json::from_value(v).unwrap()
}

fn titles(roster: &Roster, now: u64) -> Vec<String> {
    let name = |t: &str| t.to_string();
    let groups = roster.groups(now, &name);
    groups.iter().map(|g| g.title.clone()).collect()
}

#[test]
fn the_snapshot_builds_the_roster_with_the_prompt_text() {
    let tracker = Tracker::new(&infos());
    let groups = tracker.roster.groups(T0, &|t: &str| t.to_string());
    assert_eq!(
        titles(&tracker.roster, T0),
        ["Te espera · 1", "Trabajando · 1", "Por empezar · 1"]
    );
    let row = &groups[0].rows[0];
    assert_eq!(row.activity.as_deref(), Some("Quiere editar src/theme.rs"));
    assert_eq!(row.age, "8 min");
    assert_eq!(row.meta, "0,71 $");
}

#[test]
fn an_agent_state_event_moves_the_row_and_reports_a_change() {
    let mut tracker = Tracker::new(&infos());
    let changed = tracker.on(&event(json!({"event": "agent.state", "terminal": "t1",
        "state": "working", "from": "blocked", "at": "2026-12-10T10:00:00Z"})));
    assert!(changed);
    assert_eq!(
        titles(&tracker.roster, T0),
        ["Trabajando · 2", "Por empezar · 1"]
    );
    let groups = tracker.roster.groups(T0, &|t: &str| t.to_string());
    assert_eq!(groups[0].group, Group::Working);
    assert_eq!(groups[0].rows[1].activity, None, "the prompt is gone");
}

#[test]
fn a_terminal_exit_removes_the_row_and_other_events_change_nothing() {
    let mut tracker = Tracker::new(&infos());
    assert!(tracker.on(&event(
        json!({"event": "terminal.exit", "terminal": "t2", "exit_code": 0})
    )));
    assert_eq!(
        titles(&tracker.roster, T0),
        ["Te espera · 1", "Por empezar · 1"]
    );
    let output = event(json!({"event": "terminal.output", "terminal": "t1", "data": "aGk="}));
    assert!(!tracker.on(&output));
    assert!(!tracker.on(&Event::Unknown));
}

const SUBSCRIBED: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@sub", "method": "subscribe", "params": {"replay": true}}}
{"send": {"id": "@sub", "result": {}}}
{"send": {"event": "agent.state", "terminal": "t1", "state": "done", "from": "working", "at": "2026-12-10T10:00:00Z"}}
{"send": {"event": "terminal.output", "terminal": "t1", "data": "aGk="}}
{"send": {"event": "terminal.exit", "terminal": "t1", "exit_code": 0}}
"#;

/// One `agents` and one `usage`: any further request fails the script.
const REQUESTS: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@ls", "method": "ls"}}
{"send": {"id": "@ls", "result": []}}
{"recv": {"id": "@model", "method": "model"}}
{"send": {"id": "@model", "error": {"code": "bad_request", "message": "unknown method"}}}
{"recv": {"id": "@agents", "method": "agents"}}
{"send": {"id": "@agents", "result": [{"terminal": "t1", "state": "working", "since": "2026-12-10T09:50:00Z", "spend_usd": 0.71}]}}
{"recv": {"id": "@focus", "method": "focus", "params": {"focused": true}}}
{"send": {"id": "@focus", "result": {}}}
{"recv": {"id": "@usage", "method": "usage"}}
{"send": {"id": "@usage", "result": [{"provider": "claude", "spend_usd": 4.0, "tokens": 1, "window": "7d", "limit_source": "none"}, {"provider": "codex", "spend_usd": 0.84, "tokens": 1, "window": "7d", "limit_source": "none"}]}}
"#;

#[test]
fn events_update_the_roster_with_no_agents_poll_and_usage_gives_the_total() {
    use aval_desktop::features::agents::link::usage_total;
    use aval_desktop::features::workspace::link::follow_with;
    use aval_desktop_protocol::fake::{FakeCore, Script};
    use aval_desktop_protocol::link::startup;

    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(
        dir.path(),
        vec![
            Script::parse("subscribed", SUBSCRIBED).unwrap(),
            Script::parse("requests", REQUESTS).unwrap(),
        ],
    )
    .unwrap();
    let mut session = startup(core.socket(), &[], true).unwrap();
    let total = usage_total(&mut session.requests).unwrap();
    assert_eq!(total, Some(4.84));
    let mut sent = Vec::new();
    follow_with(
        session,
        total,
        |_| {},
        |roster| sent.push(roster),
        |_| {},
        |_, _| {},
    );
    core.finish().unwrap();

    let name = |t: &str| t.to_string();
    let titles: Vec<Vec<String>> = sent
        .iter()
        .map(|r| r.groups(T0, &name).into_iter().map(|g| g.title).collect())
        .collect();
    assert_eq!(
        titles,
        [
            vec!["Trabajando · 1"],
            vec!["Terminado · 1"],
            Vec::<&str>::new()
        ],
        "the snapshot, the state event and the exit; the output sends nothing"
    );
    assert_eq!(sent[0].total().as_deref(), Some("hoy 4,84 $"));
}

const SHOWN: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@sub", "method": "subscribe", "params": {"replay": true}}}
{"send": {"id": "@sub", "result": {}}}
{"send": {"event": "ui.shown", "ui": {"id": "p1", "kind": "checklist", "rev": 2, "payload": {"title": "Reintentos", "items": [{"id": "a", "text": "Leer", "done": true}]}}}}
"#;

#[test]
fn a_shown_checklist_reaches_the_ui_as_unanswered() {
    use aval_desktop::features::workspace::link::follow_with;
    use aval_desktop_protocol::fake::{FakeCore, Script};
    use aval_desktop_protocol::link::startup;

    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(
        dir.path(),
        vec![
            Script::parse("subscribed", SHOWN).unwrap(),
            Script::parse("requests", REQUESTS).unwrap(),
        ],
    )
    .unwrap();
    let mut session = startup(core.socket(), &[], true).unwrap();
    let _ = aval_desktop::features::agents::link::usage_total(&mut session.requests);
    let mut panels = Vec::new();
    follow_with(
        session,
        None,
        |_| {},
        |_| {},
        |ui| panels.push(ui),
        |_, _| {},
    );
    core.finish().unwrap();

    let got: Vec<_> = panels
        .iter()
        .map(|p| (p.id.as_str(), p.kind.as_str(), p.rev, p.answered))
        .collect();
    assert_eq!(got, [("p1", "checklist", 2, false)]);
    assert_eq!(panels[0].payload["title"], "Reintentos");
}

const FOCUS: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@a", "method": "focus", "params": {"focused": true}}}
{"send": {"id": "@a", "result": {}}}
{"recv": {"id": "@b", "method": "focus", "params": {"focused": false}}}
{"send": {"id": "@b", "result": {}}}
"#;

#[test]
fn the_focus_goes_to_core_once_per_change_over_one_connection() {
    use aval_desktop::features::agents::focus::FocusReporter;
    use aval_desktop_protocol::fake::{FakeCore, Script};

    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![Script::parse("focus", FOCUS).unwrap()]).unwrap();
    let mut reporter = FocusReporter::new(core.socket().to_path_buf());
    reporter.report(true);
    reporter.report(true);
    reporter.report(false);
    drop(reporter);
    core.finish().unwrap();
}

#[test]
fn notify_toml_sits_next_to_desktop_toml() {
    use aval_desktop::features::agents::sounds::notify_path;
    let at = |home: Option<&'static str>, xdg: Option<&'static str>| {
        notify_path(move |name: &str| match name {
            "HOME" => home.map(String::from),
            "XDG_CONFIG_HOME" => xdg.map(String::from),
            _ => None,
        })
        .map(|p| p.to_string_lossy().into_owned())
    };
    assert_eq!(
        at(Some("/h"), None).as_deref(),
        Some("/h/.config/aval/notify.toml")
    );
    assert_eq!(
        at(Some("/h"), Some("/x")).as_deref(),
        Some("/x/aval/notify.toml")
    );
    assert_eq!(
        at(Some("/h"), Some("rel")).as_deref(),
        Some("/h/.config/aval/notify.toml")
    );
    assert_eq!(at(None, None), None);
}
