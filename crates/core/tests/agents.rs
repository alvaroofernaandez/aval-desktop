use aval_desktop_core::agents::*;
use aval_desktop_core::decisions::Kind;

const T0: u64 = 1_000_000;

fn entry(terminal: &str, state: State, ago: u64) -> Entry {
    Entry {
        terminal: terminal.into(),
        state,
        since: T0 - ago,
        spend_usd: None,
        prompt: None,
        exit_code: None,
    }
}

fn name(terminal: &str) -> String {
    format!("name-{terminal}")
}

/// The five states, out of order.
fn fixture() -> Roster {
    Roster::from_snapshot(vec![
        entry("idle", State::Idle, 7200),
        entry("w-new", State::Working, 180),
        entry("done", State::Done, 1500),
        entry("blocked", State::Blocked, 480),
        entry("w-old", State::Working, 720),
        entry("err", State::Error, 60),
    ])
}

#[test]
fn groups_follow_the_board_order_with_the_longest_waiting_first() {
    let groups = fixture().groups(T0, &name);
    let shape: Vec<_> = groups
        .iter()
        .map(|g| {
            let rows: Vec<_> = g.rows.iter().map(|r| r.terminal.as_str()).collect();
            (g.title.as_str(), rows)
        })
        .collect();
    assert_eq!(
        shape,
        [
            ("Te espera · 1", vec!["blocked"]),
            ("Falló · 1", vec!["err"]),
            ("Trabajando · 2", vec!["w-old", "w-new"]),
            ("Terminado · 1", vec!["done"]),
            ("Por empezar · 1", vec!["idle"]),
        ]
    );
}

#[test]
fn a_group_with_no_agent_is_not_listed_and_the_count_is_the_total() {
    let roster = Roster::from_snapshot(vec![entry("a", State::Working, 5)]);
    assert_eq!(roster.groups(T0, &name).len(), 1);
    assert_eq!(roster.count(), 1);
    assert!(Roster::default().groups(T0, &name).is_empty());
}

#[test]
fn an_agent_state_event_moves_the_row_and_keeps_its_spend() {
    let mut roster = Roster::from_snapshot(vec![Entry {
        spend_usd: Some(0.71),
        ..entry("a", State::Working, 100)
    }]);
    roster.apply_state("a", State::Done, T0, None, None);
    let groups = roster.groups(T0, &name);
    assert_eq!(groups[0].title, "Terminado · 1");
    assert_eq!(groups[0].rows[0].meta, "0,71 $");
    roster.apply_state("b", State::Working, T0, Some(1.5), None);
    assert_eq!(roster.count(), 2, "an event can introduce an agent");
}

#[test]
fn a_blocked_row_shows_the_prompt_and_a_later_state_drops_it() {
    let mut roster = Roster::default();
    let prompt = Prompt {
        kind: Some(Kind::Permission),
        msg: Some("Quiere editar src/theme.rs".into()),
        tool: Some("Edit".into()),
    };
    roster.apply_state("a", State::Blocked, T0 - 60, None, Some(prompt));
    let row = &roster.groups(T0, &name)[0].rows[0];
    assert_eq!(row.activity.as_deref(), Some("Quiere editar src/theme.rs"));
    assert!(row.waiting);
    roster.apply_state("a", State::Working, T0, None, None);
    let row = &roster.groups(T0, &name)[0].rows[0];
    assert_eq!(row.activity, None);
    assert!(!row.waiting);
}

#[test]
fn a_blocked_row_without_a_prompt_says_it_waits() {
    let roster = Roster::from_snapshot(vec![entry("a", State::Blocked, 10)]);
    let row = &roster.groups(T0, &name)[0].rows[0];
    assert_eq!(row.activity.as_deref(), Some("te espera"));
}

#[test]
fn an_exit_removes_the_agent_but_a_failed_one_keeps_its_code() {
    let mut roster = fixture();
    roster.apply_exit("w-new", 0);
    roster.apply_exit("err", 1);
    roster.apply_exit("unknown", 0);
    assert_eq!(roster.count(), 5);
    let groups = roster.groups(T0, &name);
    let failed = &groups[1];
    assert_eq!(
        failed.rows[0].activity.as_deref(),
        Some("Falló con código 1")
    );
    assert!(
        groups
            .iter()
            .flat_map(|g| &g.rows)
            .all(|r| r.terminal != "w-new")
    );
}

#[test]
fn a_failed_row_without_an_exit_yet_has_no_code() {
    let roster = Roster::from_snapshot(vec![entry("err", State::Error, 5)]);
    let row = &roster.groups(T0, &name)[0].rows[0];
    assert_eq!(row.activity.as_deref(), Some("Falló"));
}

#[test]
fn age_reads_as_a_duration_while_active_and_as_hace_when_over() {
    let groups = fixture().groups(T0, &name);
    let age = |t: &str| {
        let rows = groups.iter().flat_map(|g| &g.rows);
        rows.clone().find(|r| r.terminal == t).unwrap().age.clone()
    };
    assert_eq!(age("blocked"), "8 min");
    assert_eq!(age("w-old"), "12 min");
    assert_eq!(age("done"), "hace 25 min");
    assert_eq!(age("idle"), "hace 2 h");
    assert_eq!(age("err"), "hace 1 min");
    let fresh = Roster::from_snapshot(vec![entry("a", State::Done, 20)]);
    assert_eq!(fresh.groups(T0, &name)[0].rows[0].age, "ahora");
    let old = Roster::from_snapshot(vec![entry("a", State::Done, 3 * 86_400)]);
    assert_eq!(old.groups(T0, &name)[0].rows[0].age, "hace 3 d");
}

#[test]
fn money_is_written_the_spanish_way() {
    assert_eq!(money(0.71), "0,71 $");
    assert_eq!(money(4.84), "4,84 $");
    assert_eq!(money(0.0), "0,00 $");
    assert_eq!(money(2.6), "2,60 $");
    assert_eq!(money(1234.5), "1234,50 $");
    assert_eq!(money(12345.678), "12.345,68 $");
}

#[test]
fn spend_and_the_total_come_from_agents_and_usage() {
    let mut roster = Roster::from_snapshot(vec![Entry {
        spend_usd: Some(2.6),
        ..entry("a", State::Done, 3600)
    }]);
    assert_eq!(roster.total(), None);
    roster.set_total(Some(4.84));
    assert_eq!(roster.total().as_deref(), Some("hoy 4,84 $"));
    assert_eq!(roster.groups(T0, &name)[0].rows[0].meta, "2,60 $");
}

#[test]
fn a_row_without_spend_has_an_empty_meta_line() {
    let roster = Roster::from_snapshot(vec![entry("a", State::Idle, 5)]);
    assert_eq!(roster.groups(T0, &name)[0].rows[0].meta, "");
}

#[test]
fn offline_dims_the_rows_and_freezes_the_age() {
    let mut roster = fixture();
    roster.set_offline(Some(T0));
    let later = roster.groups(T0 + 3600, &name);
    let blocked = &later[0].rows[0];
    assert!(blocked.dim);
    assert_eq!(blocked.age, "8 min");
    roster.set_offline(None);
    let live = roster.groups(T0 + 3600, &name);
    assert!(!live[0].rows[0].dim);
    assert_eq!(live[0].rows[0].age, "68 min");
}

#[test]
fn stop_asks_first_and_cancel_keeps_the_agent() {
    let mut roster = fixture();
    assert_eq!(roster.stop_view(), None);
    roster.ask_stop("w-old", "core-link");
    assert_eq!(
        roster.stop_view(),
        Some(StopView::Confirm {
            title: "¿Detener core-link?".into(),
            terminal: "w-old".into()
        })
    );
    roster.cancel_stop();
    assert_eq!(roster.stop_view(), None);
    assert_eq!(roster.count(), 6);
}

#[test]
fn confirming_gives_the_terminal_to_kill_once_and_the_result_line_follows() {
    let mut roster = fixture();
    assert_eq!(roster.confirm_stop(), None, "nothing was asked");
    roster.ask_stop("w-old", "core-link");
    assert_eq!(roster.confirm_stop().as_deref(), Some("w-old"));
    assert_eq!(roster.confirm_stop(), None, "kill is sent once");
    roster.stopped(Ok(()));
    assert_eq!(
        roster.stop_view(),
        Some(StopView::Result {
            ok: true,
            text: "core-link se ha detenido. Su terminal conserva la salida.".into()
        })
    );
    roster.dismiss_result();
    assert_eq!(roster.stop_view(), None);
}

#[test]
fn a_refused_stop_says_why_with_the_core_error_text() {
    let mut roster = fixture();
    roster.ask_stop("blocked", "review-bot");
    roster.confirm_stop();
    roster.stopped(Err("not_running"));
    let Some(StopView::Result { ok, text }) = roster.stop_view() else {
        panic!("no result")
    };
    assert!(!ok);
    assert_eq!(text, aval_desktop_core::i18n::error_text("not_running"));
}

#[test]
fn rfc3339_becomes_epoch_seconds() {
    assert_eq!(epoch("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(epoch("2026-12-10T10:00:00Z"), Some(1_796_896_800));
    assert_eq!(epoch("2026-12-10T10:00:00.123456Z"), Some(1_796_896_800));
    assert_eq!(epoch("2026-12-10T12:00:00+02:00"), Some(1_796_896_800));
    assert_eq!(epoch("not a time"), None);
}

#[test]
fn a_second_offline_mark_keeps_the_first_time() {
    let mut roster = fixture();
    roster.set_offline(Some(T0));
    roster.set_offline(Some(T0 + 600));
    assert_eq!(roster.groups(T0 + 3600, &name)[0].rows[0].age, "8 min");
}

#[test]
fn a_fresh_roster_keeps_the_stop_the_window_was_showing() {
    let mut shown = fixture();
    shown.ask_stop("w-old", "core-link");
    let mut fresh = fixture();
    assert_eq!(fresh.stop_view(), None);
    fresh.keep_stop_of(&shown);
    assert_eq!(fresh.stop_view(), shown.stop_view());
}

#[test]
fn the_window_focus_is_reported_only_when_it_changes() {
    let mut gate = FocusGate::default();
    assert!(gate.report(true), "the first state is sent");
    assert!(!gate.report(true), "the same state is not");
    assert!(gate.report(false));
    assert!(!gate.report(false));
}

#[test]
fn sounds_are_on_only_when_notify_toml_says_so() {
    assert!(sounds_on("[sound]\nenabled = true\nblocked = \"Ping\"\n"));
    assert!(!sounds_on("[sound]\nenabled = false\n"));
    assert!(!sounds_on("[dnd]\nstart = \"22:00\"\nend = \"08:00\"\n"));
    assert!(!sounds_on(""), "off by default");
    assert!(
        !sounds_on("[sound\nenabled = true"),
        "an unreadable file is off"
    );
}

#[test]
fn a_new_link_gets_the_focus_again() {
    let mut gate = FocusGate::default();
    gate.report(true);
    gate.lost();
    assert!(gate.report(true), "core forgot the focus with the old link");
}

#[test]
fn blocked_agents_become_decisions() {
    use aval_desktop_core::decisions::Decision;
    let mut asking = entry("t1", State::Blocked, 100);
    asking.prompt = Some(Prompt {
        kind: Some(Kind::Permission),
        msg: Some("borrar datos".into()),
        tool: Some("docker prune".into()),
    });
    let roster = Roster::from_snapshot(vec![
        entry("t3", State::Working, 50),
        asking,
        entry("t2", State::Blocked, 300),
        entry("lost", State::Blocked, 10),
    ]);
    let pane = |t: &str| (t != "lost").then(|| format!("pane-{t}"));
    let got = roster.blocked(&pane, &name);
    assert_eq!(
        got,
        vec![
            Decision {
                pane: "pane-t1".into(),
                agent: "name-t1".into(),
                kind: Some(Kind::Permission),
                msg: Some("borrar datos".into()),
                tool: Some("docker prune".into()),
                why: None,
                risk: None,
                since: T0 - 100,
            },
            Decision {
                pane: "pane-t2".into(),
                agent: "name-t2".into(),
                kind: None,
                msg: None,
                tool: None,
                why: None,
                risk: None,
                since: T0 - 300,
            },
        ]
    );
}

#[test]
fn the_offline_time_is_readable_to_carry_it_to_a_fresh_roster() {
    let mut roster = fixture();
    assert_eq!(roster.offline_since(), None);
    roster.set_offline(Some(T0));
    roster.set_offline(Some(T0 + 50));
    assert_eq!(roster.offline_since(), Some(T0));
    roster.set_offline(None);
    assert_eq!(roster.offline_since(), None);
}

#[test]
fn the_keys_walk_the_rows_in_list_order_and_stop_at_the_ends() {
    let roster = fixture();
    let order = ["blocked", "err", "w-old", "w-new", "done", "idle"];
    assert_eq!(roster.step(T0, &name, None, 1).as_deref(), Some("blocked"));
    assert_eq!(roster.step(T0, &name, None, -1).as_deref(), Some("idle"));
    for pair in order.windows(2) {
        assert_eq!(
            roster.step(T0, &name, Some(pair[0]), 1).as_deref(),
            Some(pair[1])
        );
        assert_eq!(
            roster.step(T0, &name, Some(pair[1]), -1).as_deref(),
            Some(pair[0])
        );
    }
    assert_eq!(
        roster.step(T0, &name, Some("idle"), 1).as_deref(),
        Some("idle")
    );
    assert_eq!(
        roster.step(T0, &name, Some("blocked"), -1).as_deref(),
        Some("blocked")
    );
    // A row that left (its terminal exited) starts over from the first one.
    assert_eq!(
        roster.step(T0, &name, Some("gone"), 1).as_deref(),
        Some("blocked")
    );
    assert_eq!(Roster::default().step(T0, &name, None, 1), None);
}

#[test]
fn a_fresh_roster_follows_the_link_and_keeps_the_first_offline_time() {
    let old = fixture();
    let mut down = fixture();
    down.follow_link(&old, false, T0 + 10);
    assert_eq!(down.offline_since(), Some(T0 + 10));
    let mut still = fixture();
    still.follow_link(&down, false, T0 + 99);
    assert_eq!(still.offline_since(), Some(T0 + 10));
    let mut up = fixture();
    up.follow_link(&still, true, T0 + 120);
    assert_eq!(up.offline_since(), None);
}
