//! The quit guard's copy and its core calls (#37).

use aval_desktop::features::app_life::calls::{reopen, running, stop};
use aval_desktop::features::app_life::dialogs::{close_pane, folder, quit};
use aval_desktop::features::dialogs::view::Safety;
use aval_desktop_core::app_life::{AgentState, Reopen, Summary};
use aval_desktop_core::workspace::State;
use aval_desktop_protocol::fake::{FakeCore, Script};

fn summary() -> Summary {
    Summary {
        agents: 2,
        helpers: 3,
        commands: 1,
    }
}

#[test]
fn the_quit_dialog_lists_what_runs_and_says_it_keeps_running() {
    let c = quit(&summary());
    assert_eq!(c.title, "¿Salir de aval desktop?");
    assert_eq!(
        c.subtitle,
        "Seguirán en marcha en aval. Vuelve a abrir la app para verlos."
    );
    assert_eq!(
        c.does,
        [
            "2 agentes trabajando o esperándote",
            "3 ayudantes en segundo plano",
            "1 comando en un terminal"
        ]
    );
    assert_eq!(c.labels, ["Cancelar", "Salir"]);
    assert!(matches!(c.safety, Safety::Undoable(ref t)
        if t == "Tus espacios de trabajo se guardan y vuelven como los dejaste."));
}

#[test]
fn the_close_dialog_names_the_agent_and_says_the_conversation_is_kept() {
    let c = close_pane("builder");
    assert_eq!(c.title, "¿Detener builder y cerrarlo?");
    assert_eq!(
        c.subtitle,
        "builder está trabajando. Al cerrar, se detiene."
    );
    assert_eq!(c.labels, ["Cancelar", "Detener y cerrar"]);
    assert!(matches!(c.safety, Safety::Undoable(ref t)
        if t == "La conversación se guarda. Puedes reabrirla desde el aviso que aparece después."));
}

const HELLO: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
"#;

#[test]
fn running_reads_ls_and_agents_from_core() {
    let dir = tempfile::tempdir().unwrap();
    let calls = format!(
        "{HELLO}{}",
        r#"
{"recv": {"id": "@ls", "method": "ls"}}
{"send": {"id": "@ls", "result": [{"id": "t1", "command": ["claude"], "cwd": "/", "state": "alive", "exit_code": 0}, {"id": "t2", "command": ["zsh"], "cwd": "/", "state": "alive", "exit_code": 0, "parent": "t1"}]}}
{"recv": {"id": "@ag", "method": "agents"}}
{"send": {"id": "@ag", "result": [{"terminal": "t1", "state": "working", "since": "2026-01-01T00:00:00Z"}]}}
"#
    );
    let core =
        FakeCore::serve(dir.path(), vec![Script::parse("running", &calls).unwrap()]).unwrap();
    let got = running(core.socket()).unwrap();
    core.finish().unwrap();
    assert_eq!(got.ls.len(), 2);
    assert_eq!(got.ls[1].parent.as_deref(), Some("t1"));
    assert_eq!(got.ls[0].state, State::Alive);
    assert_eq!(got.agents.len(), 1);
    assert_eq!(got.agents[0].state, AgentState::Working);
}

#[test]
fn stop_kills_each_terminal_with_its_helpers() {
    let dir = tempfile::tempdir().unwrap();
    let calls = format!(
        "{HELLO}{}",
        r#"
{"recv": {"id": "@k1", "method": "kill", "params": {"id": "t1", "children": true}}}
{"send": {"id": "@k1", "result": {}}}
{"recv": {"id": "@k2", "method": "kill", "params": {"id": "t5", "children": true}}}
{"send": {"id": "@k2", "result": {}}}
"#
    );
    let core = FakeCore::serve(dir.path(), vec![Script::parse("stop", &calls).unwrap()]).unwrap();
    stop(core.socket(), &["t1".into(), "t5".into()]).unwrap();
    core.finish().unwrap();
}

#[test]
fn reopen_runs_the_command_in_its_workspace_and_folder() {
    let dir = tempfile::tempdir().unwrap();
    let calls = format!(
        "{HELLO}{}",
        r#"
{"recv": {"id": "@run", "method": "run", "params": {"command": ["claude"], "cwd": "/work", "workspace": "aval"}}}
{"send": {"id": "@run", "result": {"id": "t9"}}}
"#
    );
    let core = FakeCore::serve(dir.path(), vec![Script::parse("run", &calls).unwrap()]).unwrap();
    let plan = Reopen::Terminal {
        workspace: "aval".into(),
        command: vec!["claude".into()],
        cwd: "/work".into(),
    };
    reopen(core.socket(), &plan).unwrap();
    core.finish().unwrap();
}

#[test]
fn the_folder_card_says_what_is_missing_and_offers_three_ways_out() {
    let c = folder("/work/api");
    assert_eq!(c.title, "No se encuentra la carpeta");
    assert_eq!(c.does, ["/work/api"]);
    assert_eq!(
        c.labels,
        [
            "Cerrar pestaña",
            "Nueva conversación en el espacio de trabajo",
            "Reintentar"
        ]
    );
}
