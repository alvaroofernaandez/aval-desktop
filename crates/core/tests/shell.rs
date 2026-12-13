use aval_desktop_core::keys::{Category, Keymap};
use aval_desktop_core::settings::State;
use aval_desktop_core::shell::{Chrome, Empty, empty, help, start_folder};
use aval_desktop_core::workspace::{BG, Node, Space, Tab, Tree};

fn tab() -> Tab {
    Tab {
        id: "t1".into(),
        name: "zsh".into(),
        layout: Node::Pane { pane: "p0".into() },
        panes: Default::default(),
    }
}

fn space(id: &str, tabs: Vec<Tab>) -> Space {
    Space {
        id: id.into(),
        name: id.into(),
        tabs,
    }
}

fn tree(spaces: Vec<Space>) -> Tree {
    Tree::from_model(spaces)
}

#[test]
fn empty_asks_for_a_space_when_there_is_none() {
    assert_eq!(empty(&tree(vec![])), Some(Empty::NoSpace));
    assert_eq!(empty(&tree(vec![space(BG, vec![])])), Some(Empty::NoSpace));
}

#[test]
fn empty_asks_for_a_terminal_when_a_space_has_no_tab() {
    assert_eq!(empty(&tree(vec![space("a", vec![])])), Some(Empty::NoTab));
}

#[test]
fn empty_is_none_when_a_tab_exists() {
    assert_eq!(empty(&tree(vec![space("a", vec![tab()])])), None);
    assert_eq!(empty(&tree(vec![space(BG, vec![tab()])])), None);
}

#[test]
fn the_start_folder_prefers_the_pane_then_home_then_root() {
    assert_eq!(start_folder(Some("/work"), Some("/srv/a")), "/work");
    assert_eq!(start_folder(None, Some("/srv/a")), "/srv/a");
    assert_eq!(start_folder(None, Some("")), "/");
    assert_eq!(start_folder(None, Some("relative")), "/");
    assert_eq!(start_folder(None, None), "/");
}

#[test]
fn the_chrome_defaults_and_round_trips_in_state() {
    let old = State::from_json(Some(r#"{"last_space": "s"}"#));
    assert_eq!(old.chrome, Chrome::default());
    assert!(!old.chrome.sidebar_hidden);
    assert!(!old.chrome.right_open);
    let state = State {
        chrome: Chrome {
            sidebar_hidden: true,
            right_open: true,
        },
        ..State::default()
    };
    assert_eq!(State::from_json(Some(&state.to_json())), state);
}

#[test]
fn help_lists_real_shortcuts_by_category_and_skips_pending_ones() {
    let keymap = Keymap::load("", true);
    let sections = help(&keymap);
    let rows: Vec<_> = sections.iter().flat_map(|s| &s.rows).collect();
    let find = |id: &str| rows.iter().find(|r| r.id == id);
    assert_eq!(find("review.open").unwrap().binding, "⌘⇧R");
    assert_eq!(find("decisions.next").unwrap().binding, "⌘J");
    assert!(find("app.help").is_some(), "the help lists itself");
    assert!(
        find("agent.usage").is_none(),
        "pending actions are left out"
    );
    assert!(find("git.open").is_some(), "git.open is built");
    assert!(
        rows.iter()
            .all(|r| !r.binding.is_empty() && !r.name.is_empty())
    );
    let order: Vec<Category> = sections.iter().map(|s| s.category).collect();
    let known: Vec<Category> = Category::ALL
        .into_iter()
        .filter(|c| order.contains(c))
        .collect();
    assert_eq!(order, known, "sections follow the chip order");
}
