use aval_desktop_core::app_life::*;
use aval_desktop_core::dialogs::Request;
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

fn closed(name: &str) -> Closed {
    Closed {
        name: name.into(),
        tab: "tab1".into(),
        workspace: "w1".into(),
        command: vec!["claude".into()],
        cwd: "/work/api".into(),
    }
}

#[test]
fn reopen_restores_the_last_closed_first() {
    let mut stack = ClosedStack::default();
    assert!(!stack.can_reopen());
    stack.push(closed("a"));
    stack.push(closed("b"));
    assert!(stack.can_reopen());
    assert_eq!(stack.pop(), Some(closed("b")));
    assert_eq!(stack.pop(), Some(closed("a")));
    assert_eq!(stack.pop(), None);
    assert!(!stack.can_reopen());
}

#[test]
fn the_stack_keeps_only_the_last_ten() {
    let mut stack = ClosedStack::default();
    for n in 0..12 {
        stack.push(closed(&n.to_string()));
    }
    let mut names = Vec::new();
    while let Some(c) = stack.pop() {
        names.push(c.name);
    }
    assert_eq!(names.len(), 10);
    assert_eq!(names[0], "11");
    assert_eq!(names[9], "2");
}

#[test]
fn reopen_splits_when_core_can_and_opens_a_terminal_before() {
    assert_eq!(
        reopen_plan(&closed("a"), true),
        Reopen::Split {
            tab: "tab1".into(),
            command: vec!["claude".into()],
            cwd: "/work/api".into()
        }
    );
    assert_eq!(
        reopen_plan(&closed("a"), false),
        Reopen::Terminal {
            workspace: "w1".into(),
            command: vec!["claude".into()],
            cwd: "/work/api".into()
        }
    );
}

#[test]
fn the_closed_and_missing_folder_copy_is_in_the_catalog() {
    for key in [
        "app_life.closed.title",
        "app_life.closed.saved",
        "app_life.closed.reopen",
        "app_life.reopen.entry",
        "app_life.folder.missing",
        "app_life.folder.hint",
        "app_life.folder.retry",
        "app_life.folder.new",
        "app_life.folder.close",
        "app_life.folder.notice",
    ] {
        assert!(aval_desktop_core::i18n::has_key(key), "{key}");
    }
}

#[test]
fn an_existing_folder_opens_there() {
    let got = resolve_folder("/work/api", "/work", Kind::Agent, |_| true);
    assert_eq!(got, Folder::Here("/work/api".into()));
}

#[test]
fn a_missing_folder_gives_an_agent_the_card() {
    let got = resolve_folder("/work/api", "/work", Kind::Agent, |p| p == "/work");
    assert_eq!(
        got,
        Folder::Card {
            path: "/work/api".into()
        }
    );
}

#[test]
fn a_missing_folder_sends_a_terminal_to_the_workspace_folder() {
    let got = resolve_folder("/work/api", "/work", Kind::Terminal, |p| p == "/work");
    assert_eq!(
        got,
        Folder::Fallback {
            cwd: "/work".into()
        }
    );
}

#[test]
fn a_terminal_with_no_workspace_folder_either_gets_the_card() {
    let got = resolve_folder("/work/api", "/work", Kind::Terminal, |_| false);
    assert_eq!(
        got,
        Folder::Card {
            path: "/work/api".into()
        }
    );
}

#[test]
fn an_idle_agent_or_a_terminal_closes_at_once() {
    for state in [None, Some(AgentState::Idle), Some(AgentState::Done)] {
        assert_eq!(close_pane(state, "pane"), Close::Now);
    }
}

#[test]
fn an_unreadable_core_still_asks_before_quitting() {
    let Request {
        id,
        destructive,
        buttons,
        ..
    } = ask_quit(false, "frame");
    assert_eq!(id, "quit");
    assert!(destructive);
    assert_eq!(buttons[0].role, aval_desktop_core::dialogs::Role::Cancel);
    assert_eq!(buttons[1].id, "quit");
    assert_eq!(ask_quit(true, "frame").id, "restart");
}

#[test]
fn closing_a_tab_asks_once_when_any_pane_works() {
    use AgentState::{Idle, Working};
    assert_eq!(close_panes([None, Some(Idle)], "tab"), Close::Now);
    assert_eq!(close_panes([], "tab"), Close::Now);
    let Close::Ask(request) = close_panes([Some(Idle), Some(Working), Some(Working)], "tab")
    else {
        panic!("expected one dialog");
    };
    assert_eq!(request.id, "close-pane");
    assert!(request.destructive);
}
