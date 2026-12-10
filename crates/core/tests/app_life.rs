use aval_desktop_core::app_life::*;
use aval_desktop_core::workspace::{Listed, State};

fn term(id: &str, state: State, parent: Option<&str>) -> Listed {
    Listed {
        id: id.into(),
        command: vec!["zsh".into()],
        cwd: "/work".into(),
        state,
        exit_code: 0,
        parent: parent.map(Into::into),
        workspace: None,
    }
}

fn agent(id: &str, state: AgentState) -> Agent {
    Agent {
        terminal: id.into(),
        state,
    }
}

#[test]
fn quit_summary_counts_running_work() {
    let ls = [
        term("t1", State::Alive, None),
        term("t2", State::Alive, None),
        term("t3", State::Alive, Some("t1")),
        term("t4", State::Alive, Some("t1")),
        term("t5", State::Alive, None),
        term("t6", State::Exited, None),
    ];
    let agents = [
        agent("t1", AgentState::Working),
        agent("t2", AgentState::Blocked),
    ];
    assert_eq!(
        Summary::of(&ls, &agents),
        Summary {
            agents: 2,
            helpers: 2,
            commands: 1
        }
    );
}

fn busy() -> Summary {
    Summary {
        agents: 2,
        helpers: 3,
        commands: 1,
    }
}

#[test]
fn zero_counts_mean_no_dialog() {
    assert!(Summary::default().is_empty());
    assert_eq!(quit(&Summary::default(), false, "window"), Quit::Now);
}

#[test]
fn running_work_asks_with_cancel_focused_and_enter_safe() {
    let Quit::Ask(request) = quit(&busy(), false, "window") else {
        panic!("expected a dialog");
    };
    assert!(request.destructive);
    assert_eq!(request.opener, "window");
    let mut host = aval_desktop_core::dialogs::Host::default();
    host.request(request);
    assert_eq!(
        host.focus(),
        Some(&aval_desktop_core::dialogs::Target::Button("cancel".into()))
    );
    assert_eq!(
        host.key(aval_desktop_core::dialogs::Key::Enter),
        aval_desktop_core::dialogs::Outcome::Ignored
    );
}

#[test]
fn the_restart_variant_has_its_own_id() {
    let Quit::Ask(quit) = quit(&busy(), true, "window") else {
        panic!("expected a dialog");
    };
    assert_eq!(quit.id, "restart");
}

#[test]
fn lines_skip_zero_counts() {
    let lines = quit_lines(&Summary {
        agents: 2,
        helpers: 0,
        commands: 1,
    });
    assert_eq!(
        lines,
        [
            "2 agentes trabajando o esperándote",
            "1 comando en un terminal"
        ]
    );
}

#[test]
fn a_working_agent_pane_asks_before_closing() {
    for state in [AgentState::Working, AgentState::Blocked] {
        let Close::Ask(request) = close_pane(Some(state), "pane") else {
            panic!("expected a dialog");
        };
        assert_eq!(request.id, "close-pane");
        assert!(request.destructive);
    }
}

#[test]
fn an_idle_agent_or_a_terminal_closes_at_once() {
    for state in [None, Some(AgentState::Idle), Some(AgentState::Done)] {
        assert_eq!(close_pane(state, "pane"), Close::Now);
    }
}
