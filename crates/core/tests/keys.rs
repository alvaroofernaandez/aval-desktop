//! The action registry, the keymap file, the leader key and the palette filter (#8).

use std::time::Instant;

use aval_desktop_core::i18n::{has_key, t};
use aval_desktop_core::keys::{
    ACTIONS, Category, Chord, Context, Entry, Keymap, Leader, LeaderKey, Nav, Outcome, Palette,
    entries, filter, leader_key, list_move, nav, terminal_bytes,
};

const NO_AGENT: Context = Context {
    agent_in_pane: false,
    can_reopen: false,
    model: false,
};
const AGENT: Context = Context {
    agent_in_pane: true,
    can_reopen: false,
    model: false,
};

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap()
}

fn row<'a>(rows: &'a [Entry], id: &str) -> &'a Entry {
    rows.iter().find(|e| e.id == id).unwrap()
}

fn cell_keys(leader: &Leader, ctx: &Context) -> String {
    leader
        .cells(ctx)
        .iter()
        .map(|c| c.key.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Two actions on one chord or leader key: only one of them could ever run.
#[test]
fn no_two_actions_share_a_chord_or_a_leader_key() {
    for (i, action) in ACTIONS.iter().enumerate() {
        for other in &ACTIONS[..i] {
            if action.chord.is_some() {
                assert_ne!(action.chord, other.chord, "{} and {}", action.id, other.id);
            }
            if action.leader.is_some() {
                assert_ne!(
                    action.leader, other.leader,
                    "{} and {}",
                    action.id, other.id
                );
            }
        }
    }
}

#[test]
fn registry_ids_are_unique_and_in_palette() {
    assert!(ACTIONS.len() > 40, "the registry is the Herdr action set");
    let keymap = Keymap::load("", true);
    let rows = entries(&keymap, &NO_AGENT);
    assert_eq!(rows.len(), ACTIONS.len());
    for (i, action) in ACTIONS.iter().enumerate() {
        assert!(
            ACTIONS[..i].iter().all(|a| a.id != action.id),
            "{} is twice in the registry",
            action.id
        );
        let (noun, verb) = action.id.split_once('.').unwrap();
        assert!(!noun.is_empty() && !verb.is_empty(), "{}", action.id);
        assert!(
            has_key(&format!("keys.action.{}", action.id)),
            "{}",
            action.id
        );
        let shown = &row(&rows, action.id).binding;
        match action.chord {
            Some(c) => assert_eq!(shown, &chord(c).glyphs(true), "{}", action.id),
            // A palette-only entry (the hub pages) has no keys at all.
            None if action.leader.is_none() => assert!(shown.is_empty(), "{}", action.id),
            None => assert!(shown.starts_with("⌃Espacio "), "{}: {shown}", action.id),
        }
    }
}

#[test]
fn leader_cells_have_copy() {
    for action in ACTIONS.iter().filter(|a| a.leader.is_some()) {
        assert!(
            has_key(&format!("keys.leader.{}", action.id)),
            "{}",
            action.id
        );
    }
    assert!(has_key("keys.leader.group.a"));
}

#[test]
fn default_bindings_do_not_conflict_on_either_platform() {
    for mac in [true, false] {
        // An empty `[bindings]` runs the conflict check; no table skips it.
        for text in ["", "[bindings]\n"] {
            let keymap = Keymap::load(text, mac);
            assert!(keymap.errors.is_empty(), "mac={mac}: {:?}", keymap.errors);
        }
    }
}

#[test]
fn the_board_rows_show_their_name_and_binding() {
    let rows = entries(&Keymap::load("", true), &NO_AGENT);
    let shown = |id: &str| {
        let e = row(&rows, id);
        (e.name.clone(), e.binding.clone())
    };
    let pair = |n: &str, b: &str| (n.to_string(), b.to_string());
    assert_eq!(
        shown("pane.split_right"),
        pair("Dividir panel a la derecha", "⌘D")
    );
    assert_eq!(shown("pane.split_down"), pair("Dividir panel abajo", "⌘⇧D"));
    assert_eq!(shown("pane.close"), pair("Cerrar panel", "⌘W"));
    assert_eq!(shown("pane.zoom"), pair("Ampliar panel", "⌘⇧↵"));
    assert_eq!(
        shown("agent.stop"),
        pair("Detener al agente de este panel", "⌃Espacio a s")
    );
    assert_eq!(
        shown("agent.next_waiting"),
        pair("Ir al panel del agente que te espera", "⌃Espacio a n")
    );
    assert_eq!(
        shown("review.open"),
        pair("Revisar los cambios de este panel", "⌘⇧R")
    );
}

/// Ctrl+C and Ctrl+V belong to the shell on Linux, so copy and paste take
/// Ctrl+Shift, like any Linux terminal.
#[test]
fn linux_copy_and_paste_leave_ctrl_c_to_the_shell() {
    let keymap = Keymap::load("", false);
    assert_eq!(keymap.action_for(&chord("ctrl-c")), None);
    assert_eq!(keymap.action_for(&chord("ctrl-v")), None);
    assert_eq!(
        keymap.action_for(&chord("ctrl-shift-c")),
        Some("terminal.copy")
    );
    assert_eq!(
        keymap.action_for(&chord("ctrl-shift-v")),
        Some("terminal.paste")
    );
}

#[test]
fn linux_maps_cmd_to_ctrl() {
    let keymap = Keymap::load("", false);
    assert_eq!(
        keymap.action_for(&chord("ctrl-d")),
        Some("pane.split_right")
    );
    assert_eq!(keymap.action_for(&chord("cmd-d")), None);
    assert_eq!(
        row(&entries(&keymap, &NO_AGENT), "pane.split_right").binding,
        "Ctrl+D"
    );
}

#[test]
fn chords_parse_in_any_order_and_reject_bad_keys() {
    assert_eq!(chord("shift-cmd-d"), chord("cmd-shift-d"));
    assert_eq!(chord("cmd-shift-d").to_string(), "cmd-shift-d");
    assert_eq!(chord("cmd--").glyphs(true), "⌘-");
    assert!(Chord::parse("cmd-").is_err());
    assert!(Chord::parse("cmd-ñandú").is_err());
    assert!(Chord::parse("").is_err());
    // A bare letter would eat typing.
    assert!(Chord::parse("j").is_err());
    assert!(Chord::parse("shift-j").is_err());
    assert!(Chord::parse("f2").is_ok());
}

#[test]
fn a_binding_in_the_file_replaces_the_default() {
    let keymap = Keymap::load("[bindings]\n\"pane.split_right\" = \"cmd-e\"\n", true);
    assert!(keymap.errors.is_empty(), "{:?}", keymap.errors);
    assert_eq!(keymap.action_for(&chord("cmd-e")), Some("pane.split_right"));
    assert_eq!(keymap.action_for(&chord("cmd-d")), None);
    assert_eq!(
        row(&entries(&keymap, &NO_AGENT), "pane.split_right").binding,
        "⌘E"
    );
}

#[test]
fn an_unknown_action_is_an_error_naming_key_and_id_and_defaults_stay() {
    let keymap = Keymap::load("[bindings]\n\"pane.nope\" = \"cmd-e\"\n", true);
    assert_eq!(keymap.errors.len(), 1);
    let text = keymap.errors[0].to_string();
    assert!(
        text.contains("cmd-e") && text.contains("pane.nope"),
        "{text}"
    );
    assert_eq!(keymap.action_for(&chord("cmd-d")), Some("pane.split_right"));
    assert_eq!(keymap.action_for(&chord("cmd-e")), None);
}

#[test]
fn a_malformed_key_is_an_error_naming_key_and_action_and_the_default_stays() {
    let keymap = Keymap::load("[bindings]\n\"pane.split_right\" = \"cmd-ñandú\"\n", true);
    assert_eq!(keymap.errors.len(), 1);
    let text = keymap.errors[0].to_string();
    assert!(
        text.contains("cmd-ñandú") && text.contains("pane.split_right"),
        "{text}"
    );
    assert_eq!(keymap.action_for(&chord("cmd-d")), Some("pane.split_right"));
}

#[test]
fn two_actions_on_one_binding_conflict_and_neither_changes() {
    let file = "[bindings]\n\"pane.split_right\" = \"cmd-e\"\n\"pane.split_down\" = \"cmd-e\"\n";
    let keymap = Keymap::load(file, true);
    assert_eq!(keymap.errors.len(), 1);
    let text = keymap.errors[0].to_string();
    assert!(
        text.contains("pane.split_right") && text.contains("pane.split_down"),
        "{text}"
    );
    assert_eq!(keymap.action_for(&chord("cmd-d")), Some("pane.split_right"));
    assert_eq!(
        keymap.action_for(&chord("cmd-shift-d")),
        Some("pane.split_down")
    );
    assert_eq!(keymap.action_for(&chord("cmd-e")), None);
}

#[test]
fn an_override_on_a_default_of_another_action_conflicts() {
    let keymap = Keymap::load("[bindings]\n\"pane.close\" = \"cmd-d\"\n", true);
    assert_eq!(keymap.errors.len(), 1);
    let text = keymap.errors[0].to_string();
    assert!(
        text.contains("pane.close") && text.contains("pane.split_right"),
        "{text}"
    );
    assert_eq!(keymap.action_for(&chord("cmd-w")), Some("pane.close"));
    assert_eq!(keymap.action_for(&chord("cmd-d")), Some("pane.split_right"));
}

#[test]
fn swapping_two_bindings_is_not_a_conflict() {
    let file =
        "[bindings]\n\"pane.split_right\" = \"cmd-shift-d\"\n\"pane.split_down\" = \"cmd-d\"\n";
    let keymap = Keymap::load(file, true);
    assert!(keymap.errors.is_empty(), "{:?}", keymap.errors);
    assert_eq!(keymap.action_for(&chord("cmd-d")), Some("pane.split_down"));
}

#[test]
fn a_file_that_is_not_toml_keeps_the_defaults() {
    let keymap = Keymap::load("[bindings\n", true);
    assert_eq!(keymap.errors.len(), 1);
    assert_eq!(keymap.action_for(&chord("cmd-d")), Some("pane.split_right"));
}

#[test]
fn the_leader_shows_the_board_levels() {
    let mut leader = Leader::default();
    assert!(!leader.is_open());
    leader.open();
    assert_eq!(
        cell_keys(&leader, &NO_AGENT),
        "v s x z h l t n a r i k g e , ?"
    );
    assert_eq!(leader.press(LeaderKey::Char('a'), &NO_AGENT), Outcome::Stay);
    assert_eq!(leader.title_key(), "keys.leader.group.a");
    assert_eq!(cell_keys(&leader, &NO_AGENT), "o n s r d u");
    let cells = leader.cells(&NO_AGENT);
    assert_eq!(t(&cells[1].label), "Siguiente en espera");
}

#[test]
fn leader_a_then_n_runs_the_next_waiting_agent() {
    let mut leader = Leader::default();
    leader.open();
    leader.press(LeaderKey::Char('a'), &NO_AGENT);
    assert_eq!(
        leader.press(LeaderKey::Char('n'), &NO_AGENT),
        Outcome::Run("agent.next_waiting")
    );
    assert!(!leader.is_open());
}

#[test]
fn leader_backspace_goes_up_and_escape_closes() {
    let mut leader = Leader::default();
    leader.open();
    leader.press(LeaderKey::Char('a'), &NO_AGENT);
    assert_eq!(leader.press(LeaderKey::Back, &NO_AGENT), Outcome::Stay);
    assert_eq!(
        cell_keys(&leader, &NO_AGENT),
        "v s x z h l t n a r i k g e , ?"
    );
    assert_eq!(leader.press(LeaderKey::Back, &NO_AGENT), Outcome::Stay);
    assert!(leader.is_open());
    assert_eq!(leader.press(LeaderKey::Escape, &NO_AGENT), Outcome::Closed);
    assert!(!leader.is_open());
}

#[test]
fn leader_unbound_and_disabled_letters_keep_the_island_open() {
    let mut leader = Leader::default();
    leader.open();
    assert_eq!(leader.press(LeaderKey::Char('q'), &NO_AGENT), Outcome::Stay);
    assert!(leader.is_open());
    // Core07 gate: split needs aval 0.7.
    assert_eq!(leader.press(LeaderKey::Char('v'), &AGENT), Outcome::Stay);
    leader.press(LeaderKey::Char('a'), &NO_AGENT);
    assert_eq!(leader.press(LeaderKey::Char('s'), &NO_AGENT), Outcome::Stay);
    assert!(leader.is_open());
    let stop = leader
        .cells(&NO_AGENT)
        .into_iter()
        .find(|c| c.key == 's')
        .unwrap();
    assert!(!stop.enabled);
    assert_eq!(
        leader.press(LeaderKey::Char('s'), &AGENT),
        Outcome::Run("agent.stop")
    );
}

#[test]
fn the_gates_disable_what_core_cannot_do_yet() {
    let rows = entries(&Keymap::load("", true), &NO_AGENT);
    assert!(!row(&rows, "pane.split_right").enabled);
    assert!(!row(&rows, "agent.stop").enabled);
    assert!(row(&rows, "app.palette").enabled);
    let rows = entries(&Keymap::load("", true), &AGENT);
    assert!(row(&rows, "agent.stop").enabled);
}

#[test]
fn the_agent_list_opens_without_a_running_agent() {
    let rows = entries(&Keymap::load("", true), &NO_AGENT);
    assert!(row(&rows, "agent.list").enabled);
}

fn names(rows: &[Entry], hits: &[usize]) -> Vec<String> {
    hits.iter().map(|&i| rows[i].name.clone()).collect()
}

#[test]
fn the_filter_is_fuzzy_ranked_and_folds_accents() {
    let rows = entries(&Keymap::load("", true), &AGENT);
    let hits = filter(&rows, "cerrar", None, &[]);
    assert_eq!(names(&rows, &hits)[0], "Cerrar panel");
    // Subsequence: "dpd" is D(ividir) p(anel) d(erecha).
    let hits = filter(&rows, "dpd", None, &[]);
    assert!(names(&rows, &hits).contains(&"Dividir panel a la derecha".to_string()));
    // No accent typed, accent in the name.
    let hits = filter(&rows, "revision", None, &[]);
    assert!(!hits.is_empty());
    assert!(filter(&rows, "zzzzqq", None, &[]).is_empty());
}

#[test]
fn the_chip_narrows_to_its_category() {
    let rows = entries(&Keymap::load("", true), &AGENT);
    let hits = filter(&rows, "", Some(Category::Agents), &[]);
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|&i| rows[i].category == Category::Agents));
    assert!(hits.len() < rows.len());
}

#[test]
fn an_empty_query_lists_recent_first_and_disabled_last() {
    let rows = entries(&Keymap::load("", true), &NO_AGENT);
    let hits = filter(&rows, "", None, &["app.quit", "app.palette"]);
    assert_eq!(rows[hits[0]].id, "app.quit");
    assert_eq!(rows[hits[1]].id, "app.palette");
    let first_disabled = hits.iter().position(|&i| !rows[i].enabled).unwrap();
    assert!(hits[first_disabled..].iter().all(|&i| !rows[i].enabled));
    assert_eq!(hits.len(), rows.len());
}

#[test]
fn filtering_500_actions_takes_under_16_ms_a_key() {
    let rows: Vec<Entry> = (0..500)
        .map(|n| Entry {
            id: "x.y",
            name: format!("Accion numero {n} para el panel de agentes"),
            category: Category::Panes,
            binding: String::new(),
            enabled: n % 7 != 0,
        })
        .collect();
    let query = "revisar cambios del agente";
    let mut worst = std::time::Duration::ZERO;
    for end in 1..=query.len() {
        let start = Instant::now();
        let _ = filter(&rows, &query[..end], None, &[]);
        worst = worst.max(start.elapsed());
    }
    assert!(worst.as_millis() < 16, "worst key took {worst:?}");
}

#[test]
fn j_and_k_move_a_list_unless_a_text_input_has_focus() {
    assert_eq!(list_move("j", false), Some(1));
    assert_eq!(list_move("k", false), Some(-1));
    assert_eq!(list_move("j", true), None);
    assert_eq!(list_move("x", false), None);
}

#[test]
fn word_jumps_send_their_escape_sequences() {
    assert_eq!(terminal_bytes("terminal.word_left"), Some(&b"\x1bb"[..]));
    assert_eq!(terminal_bytes("terminal.word_right"), Some(&b"\x1bf"[..]));
    assert_eq!(
        terminal_bytes("terminal.delete_word"),
        Some(&b"\x1b\x7f"[..])
    );
    assert_eq!(terminal_bytes("pane.close"), None);
}

#[test]
fn palette_keys_have_names() {
    assert_eq!(nav("up"), Some(Nav::Up));
    assert_eq!(nav("down"), Some(Nav::Down));
    assert_eq!(nav("enter"), Some(Nav::Run));
    assert_eq!(nav("tab"), Some(Nav::NextChip));
    assert_eq!(nav("escape"), Some(Nav::Close));
    assert_eq!(nav("backspace"), Some(Nav::Erase));
    assert_eq!(nav("a"), None);
}

#[test]
fn leader_keys_come_from_names_and_typed_text() {
    assert_eq!(leader_key("escape", None), Some(LeaderKey::Escape));
    assert_eq!(leader_key("backspace", None), Some(LeaderKey::Back));
    assert_eq!(leader_key("a", Some("a")), Some(LeaderKey::Char('a')));
    assert_eq!(leader_key("/", Some("?")), Some(LeaderKey::Char('?')));
    assert_eq!(leader_key("shift", None), None);
    assert_eq!(leader_key("left", None), None);
}

#[test]
fn tab_cycles_the_chips_and_wraps_to_todo() {
    let mut palette = Palette::default();
    let mut seen = Vec::new();
    for _ in 0..6 {
        palette.next_chip();
        seen.push(palette.chip);
    }
    assert_eq!(
        seen,
        vec![
            Some(Category::Panes),
            Some(Category::Agents),
            Some(Category::Review),
            Some(Category::Git),
            Some(Category::Settings),
            None
        ]
    );
}

#[test]
fn typing_edits_the_query_and_resets_the_selection() {
    let mut palette = Palette {
        selected: 3,
        ..Palette::default()
    };
    palette.input("pa", 10);
    assert_eq!((palette.query.as_str(), palette.selected), ("pa", 0));
    palette.selected = 2;
    palette.erase();
    assert_eq!((palette.query.as_str(), palette.selected), ("p", 0));
}

#[test]
fn j_and_k_move_the_selection_while_the_query_is_empty() {
    let mut palette = Palette::default();
    palette.input("j", 5);
    palette.input("j", 5);
    assert_eq!((palette.query.as_str(), palette.selected), ("", 2));
    palette.input("k", 5);
    assert_eq!(palette.selected, 1);
    // Once something is typed, they are letters.
    palette.input("p", 5);
    palette.input("j", 5);
    assert_eq!(palette.query, "pj");
}

#[test]
fn the_selection_stays_inside_the_list() {
    let mut palette = Palette::default();
    palette.move_by(-1, 3);
    assert_eq!(palette.selected, 0);
    palette.move_by(1, 3);
    palette.move_by(1, 3);
    palette.move_by(1, 3);
    assert_eq!(palette.selected, 2);
    palette.move_by(1, 0);
    assert_eq!(palette.selected, 0);
}

#[test]
fn enter_runs_the_selected_enabled_action_only() {
    let rows = entries(&Keymap::load("", true), &NO_AGENT);
    let hits = filter(&rows, "", None, &["app.palette"]);
    let mut palette = Palette::default();
    assert_eq!(palette.run(&rows, &hits), Some("app.palette"));
    // The last hit is a disabled action: nothing runs.
    palette.move_by(1000, hits.len());
    assert_eq!(palette.run(&rows, &hits), None);
    // No results: nothing runs.
    assert_eq!(Palette::default().run(&rows, &[]), None);
}

#[test]
fn settings_opens_in_the_window() {
    let rows = entries(&Keymap::load("", true), &NO_AGENT);
    assert!(row(&rows, "app.settings").enabled);
}

#[test]
fn command_j_jumps_to_the_next_decision() {
    let action = aval_desktop_core::keys::action("decisions.next");
    assert_eq!(action.and_then(|a| a.chord), Some("cmd-j"));
    let keymap = Keymap::load("", true);
    assert_eq!(keymap.action_for(&chord("cmd-j")), Some("decisions.next"));
    assert!(row(&entries(&keymap, &NO_AGENT), "decisions.next").enabled);
}

/// `pane.reopen` sits on Cmd+Alt+T and is enabled only once a pane was closed.
#[test]
fn reopen_is_enabled_only_when_a_pane_was_closed() {
    let keymap = Keymap::load("", true);
    assert_eq!(keymap.action_for(&chord("cmd-alt-t")), Some("pane.reopen"));
    let closed = Context {
        agent_in_pane: false,
        can_reopen: true,
        model: false,
    };
    assert!(!row(&entries(&keymap, &NO_AGENT), "pane.reopen").enabled);
    assert!(row(&entries(&keymap, &closed), "pane.reopen").enabled);
}

/// With the tree from core's `model` (G1) the actions it can do turn on; the
/// ones it cannot (zoom, rename) and the unbuilt ones stay off.
#[test]
fn the_model_turns_on_what_core_can_do() {
    let ctx = Context {
        agent_in_pane: false,
        can_reopen: false,
        model: true,
    };
    let rows = entries(&Keymap::load("", true), &ctx);
    for id in [
        "pane.split_right",
        "pane.split_down",
        "pane.close",
        "pane.swap_left",
        "pane.swap_right",
        "pane.swap_up",
        "pane.swap_down",
        "tab.new",
        "tab.close",
        "space.new",
    ] {
        assert!(row(&rows, id).enabled, "{id}");
    }
    assert!(!row(&rows, "pane.zoom").enabled, "pane.zoom");
    let old = entries(&Keymap::load("", true), &NO_AGENT);
    assert!(!row(&old, "pane.split_right").enabled, "a core before G1");
}

/// `review.open` is a real action: bound, enabled with no agent in the pane, and
/// still on the leader's `r`.
#[test]
fn review_open_is_a_real_action() {
    let action = aval_desktop_core::keys::action("review.open");
    assert_eq!(action.and_then(|a| a.leader), Some("r"));
    let keymap = Keymap::load("", true);
    assert_eq!(
        keymap.action_for(&chord("cmd-shift-r")),
        Some("review.open")
    );
    assert!(row(&entries(&keymap, &NO_AGENT), "review.open").enabled);
}

/// `inbox.open` is a real action: enabled with no agent in the pane, listed in
/// the palette, still on the leader's `i`, and bound to no chord.
#[test]
fn inbox_open_is_a_real_action() {
    let action = aval_desktop_core::keys::action("inbox.open");
    assert_eq!(action.and_then(|a| a.leader), Some("i"));
    let keymap = Keymap::load("", true);
    assert!(row(&entries(&keymap, &NO_AGENT), "inbox.open").enabled);
}

#[test]
fn shell_actions_are_real() {
    use aval_desktop_core::keys::{Gate, action};
    for id in [
        "layout.toggle_sidebar",
        "layout.toggle_right",
        "window.minimize",
        "app.hide",
        "app.help",
        "agent.usage",
        "git.open",
    ] {
        let gate = action(id).unwrap().gate;
        assert_eq!(gate, Gate::Open, "{id} is a real action");
        assert!(action(id).unwrap().enabled(&NO_AGENT), "{id} is enabled");
    }
}

/// Copy, paste, find and the font zoom are real actions: each keeps its chord
/// and is enabled with no agent in the pane. Select all is still unbuilt.
#[test]
fn the_terminal_io_actions_are_real() {
    let keymap = Keymap::load("", true);
    let rows = entries(&keymap, &NO_AGENT);
    for (id, key) in [
        ("terminal.copy", "cmd-c"),
        ("terminal.paste", "cmd-v"),
        ("terminal.search", "cmd-f"),
        ("app.zoom_in", "cmd-="),
        ("app.zoom_out", "cmd--"),
        ("app.zoom_reset", "cmd-0"),
    ] {
        assert_eq!(keymap.action_for(&chord(key)), Some(id), "{id}");
        assert!(row(&rows, id).enabled, "{id}");
    }
    assert!(!row(&rows, "terminal.select_all").enabled);
}

/// The tab, space and pane-focus actions are real. Switching is local, so it
/// needs no model; renaming and moving the focus read core's model.
#[test]
fn tab_space_and_pane_focus_actions_are_real() {
    let keymap = Keymap::load("", true);
    let old = entries(&keymap, &NO_AGENT);
    let ctx = Context {
        agent_in_pane: false,
        can_reopen: false,
        model: true,
    };
    let model = entries(&keymap, &ctx);
    let mut local = vec!["tab.next", "tab.prev", "space.next", "space.prev"];
    let numbered: Vec<String> = (1..=9)
        .flat_map(|n| [format!("tab.select_{n}"), format!("space.select_{n}")])
        .collect();
    local.extend(numbered.iter().map(String::as_str));
    for id in local {
        assert!(row(&old, id).enabled, "{id} with no model");
        assert!(row(&model, id).enabled, "{id}");
    }
    for id in [
        "tab.rename",
        "space.rename",
        "pane.go_left",
        "pane.go_right",
        "pane.go_up",
        "pane.go_down",
    ] {
        assert!(!row(&old, id).enabled, "{id} needs core's model");
        assert!(row(&model, id).enabled, "{id}");
    }
}

/// `kanban.open` opens the board: Cmd+Shift+B (no shell control key) and the
/// no leader key (the leader grid follows the Herdr board).
#[test]
fn kanban_open_is_a_real_action() {
    let action = aval_desktop_core::keys::action("kanban.open");
    assert_eq!(action.and_then(|a| a.chord), Some("cmd-shift-b"));
    assert_eq!(action.and_then(|a| a.leader), None);
    let keymap = Keymap::load("", true);
    assert!(row(&entries(&keymap, &NO_AGENT), "kanban.open").enabled);
}

/// Pinning is an action, never a bare letter. Its chord is Cmd+Shift+P on
/// macOS and Ctrl+Shift+P on Linux; Ctrl+P stays the shell's history key.
#[test]
fn the_pin_action_has_a_chord_that_leaves_the_shell_its_keys() {
    let mac = Keymap::load("", true);
    assert_eq!(mac.action_for(&chord("cmd-shift-p")), Some("panels.pin"));
    assert!(row(&entries(&mac, &NO_AGENT), "panels.pin").enabled);
    let linux = Keymap::load("", false);
    assert_eq!(linux.action_for(&chord("ctrl-shift-p")), Some("panels.pin"));
    assert_eq!(linux.action_for(&chord("ctrl-p")), None);
}

/// The hub opens on Cmd+Shift+A; only Resumen has a page, so only its entry is on.
#[test]
fn the_hub_opens_on_a_chord_and_only_resumen_has_an_entry() {
    use aval_desktop_core::hub::{OPEN, Page};
    let keymap = Keymap::load("", true);
    assert_eq!(keymap.action_for(&chord("cmd-shift-a")), Some(OPEN));
    let rows = entries(&keymap, &NO_AGENT);
    assert!(row(&rows, OPEN).enabled);
    for page in Page::ALL {
        assert_eq!(row(&rows, page.action()).enabled, page.built(), "{page:?}");
    }
}
