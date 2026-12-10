//! Which key runs what: the leader, the chords, and what goes on to the terminal (#8).

use aval_desktop::features::keys::state::{Keys, Press};
use aval_desktop_core::keys::Context;
use gpui::Keystroke;

const NO_AGENT: Context = Context {
    agent_in_pane: false,
    can_reopen: false,
    model: false,
};

/// The platform modifier: the keymap maps cmd to ctrl off macOS, so a chord
/// written `cmd-q` in the keymap arrives as `ctrl-q` there.
const CMD: &str = if cfg!(target_os = "macos") {
    "cmd"
} else {
    "ctrl"
};

fn press(keys: &mut Keys, key: &str) -> Press {
    // `Keystroke::parse` wants `'static`; a leaked test string is fine.
    let key: &'static str = Box::leak(key.replace("cmd-", &format!("{CMD}-")).into_boxed_str());
    keys.on_key(&Keystroke::parse(key).unwrap(), &NO_AGENT)
}

/// A typed character, as GPUI reports it: the key and the text it makes.
fn typed(keys: &mut Keys, text: &str) -> Press {
    let ks = Keystroke {
        key: text.to_string(),
        key_char: Some(text.to_string()),
        ..Keystroke::default()
    };
    keys.on_key(&ks, &NO_AGENT)
}

#[test]
fn keys_that_are_not_bound_go_to_the_terminal() {
    let mut keys = Keys::default();
    for key in ["j", "k", "d", "ctrl-c", "ctrl-d", "enter", "up", "shift-a"] {
        assert_eq!(press(&mut keys, key), Press::Pass, "{key}");
    }
}

#[test]
fn a_bound_chord_runs_its_enabled_action() {
    let mut keys = Keys::default();
    assert_eq!(press(&mut keys, "cmd-q"), Press::Run("app.quit"));
    assert_eq!(press(&mut keys, "cmd-k"), Press::Run("app.palette"));
    assert_eq!(
        press(&mut keys, "alt-left"),
        Press::Run("terminal.word_left")
    );
    assert_eq!(press(&mut keys, "ctrl-space"), Press::Run("leader.open"));
}

#[test]
fn a_bound_chord_of_a_disabled_action_goes_on_to_the_terminal() {
    let mut keys = Keys::default();
    // Splitting waits for aval 0.7.
    assert_eq!(press(&mut keys, "cmd-d"), Press::Pass);
}

#[test]
fn the_keymap_file_rebinds_a_chord() {
    let mut keys = Keys::from_text("[bindings]\n\"app.quit\" = \"cmd-e\"\n");
    assert!(keys.errors().is_empty());
    assert_eq!(press(&mut keys, "cmd-e"), Press::Run("app.quit"));
    assert_eq!(press(&mut keys, "cmd-q"), Press::Pass);
}

#[test]
fn a_bad_keymap_file_keeps_the_defaults_and_reports() {
    let mut keys = Keys::from_text("[bindings]\n\"app.nope\" = \"cmd-e\"\n");
    assert_eq!(keys.errors().len(), 1);
    assert_eq!(press(&mut keys, "cmd-q"), Press::Run("app.quit"));
}

#[test]
fn leader_a_then_n_runs_and_closes() {
    let mut keys = Keys::default();
    keys.leader.open();
    assert_eq!(typed(&mut keys, "a"), Press::Handled);
    assert_eq!(typed(&mut keys, "n"), Press::Run("agent.next_waiting"));
    assert!(!keys.leader.is_open());
    // Closed again: `a` is a plain key.
    assert_eq!(typed(&mut keys, "a"), Press::Pass);
}

#[test]
fn leader_backspace_goes_up_and_escape_closes() {
    let mut keys = Keys::default();
    keys.leader.open();
    typed(&mut keys, "a");
    assert_eq!(keys.leader.level(), Some('a'));
    assert_eq!(press(&mut keys, "backspace"), Press::Handled);
    assert_eq!(keys.leader.level(), None);
    assert_eq!(press(&mut keys, "escape"), Press::Handled);
    assert!(!keys.leader.is_open());
}

#[test]
fn the_open_island_takes_every_key() {
    let mut keys = Keys::default();
    keys.leader.open();
    assert_eq!(typed(&mut keys, "q"), Press::Handled);
    assert_eq!(press(&mut keys, "cmd-q"), Press::Handled);
    assert!(keys.leader.is_open());
}

#[test]
fn the_palette_remembers_what_ran_last_first() {
    let mut keys = Keys::default();
    keys.ran("app.quit");
    keys.ran("app.palette");
    keys.ran("app.quit");
    assert_eq!(keys.recent(), ["app.quit", "app.palette"]);
}

/// No key name in the views: core names the keys (`nav`, `leader_key`).
#[test]
fn the_keys_feature_has_no_key_name_literals() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/features/keys");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for (n, line) in text.lines().enumerate() {
            let named = [
                "escape",
                "enter",
                "backspace",
                "tab",
                "space",
                "up",
                "down",
                "left",
                "right",
            ];
            if named.iter().any(|k| line.contains(&format!("\"{k}\""))) {
                found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
