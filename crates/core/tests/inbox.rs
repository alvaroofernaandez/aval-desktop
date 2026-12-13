use aval_desktop_core::inbox::{Inbox, Kind};

fn blocked(inbox: &mut Inbox, terminal: &str, now: u64) {
    inbox.raise(terminal, Kind::Blocked, "aval", None, now);
}

fn first_id(inbox: &Inbox) -> u64 {
    let v = inbox.view(1_000_000);
    v.fresh.iter().chain(&v.older).next().unwrap().id
}

#[test]
fn two_blocked_events_one_notice() {
    let mut inbox = Inbox::default();
    blocked(&mut inbox, "t1", 10);
    blocked(&mut inbox, "t1", 20);
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox.unread(), 1);
    let v = inbox.view(20);
    assert_eq!(v.fresh[0].times, None);
}

#[test]
fn a_repeat_after_read_bumps_time_and_counter() {
    let mut inbox = Inbox::default();
    blocked(&mut inbox, "t1", 10);
    let id = first_id(&inbox);
    inbox.open(id);
    assert_eq!(inbox.unread(), 0);
    blocked(&mut inbox, "t1", 90);
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox.unread(), 1);
    let v = inbox.view(90);
    assert_eq!(v.fresh[0].times.as_deref(), Some("2 veces"));
    assert_eq!(v.fresh[0].age, "ahora");
}

#[test]
fn a_notice_clears_when_the_agent_leaves_blocked_and_its_counter_lives_on() {
    let mut inbox = Inbox::default();
    blocked(&mut inbox, "t1", 10);
    inbox.resolve_blocked("t1");
    assert_eq!(inbox.unread(), 0);
    assert!(inbox.view(11).fresh.is_empty());
    blocked(&mut inbox, "t1", 30);
    let v = inbox.view(30);
    assert_eq!(v.fresh[0].times.as_deref(), Some("2 veces"));
}

#[test]
fn done_and_error_stay_until_read() {
    let mut inbox = Inbox::default();
    inbox.raise("t1", Kind::Done, "aval", None, 1);
    inbox.raise("t2", Kind::Error, "aval", None, 2);
    inbox.resolve_blocked("t1");
    inbox.resolve_blocked("t2");
    assert_eq!(inbox.unread(), 2);
}

#[test]
fn the_badge_equals_the_unread_count_in_five_sequences() {
    // Each step: b = blocked t1, r = resolve t1, d = done t2, o = open the
    // newest, a = mark all read, g = terminal t2 gone.
    let cases: [(&str, u32); 5] = [("bb", 1), ("br", 0), ("bdo", 1), ("bdoa", 0), ("bdog", 1)];
    for (steps, want) in cases {
        let mut inbox = Inbox::default();
        for (i, step) in steps.chars().enumerate() {
            let now = i as u64;
            match step {
                'b' => blocked(&mut inbox, "t1", now),
                'r' => inbox.resolve_blocked("t1"),
                'd' => inbox.raise("t2", Kind::Done, "aval", None, now),
                'o' => {
                    let id = inbox.view(now).fresh[0].id;
                    inbox.open(id);
                }
                'a' => inbox.mark_all_read(),
                'g' => inbox.terminal_gone("t2"),
                _ => unreachable!(),
            }
        }
        assert_eq!(inbox.unread(), want, "{steps}");
        assert_eq!(inbox.badge(true), want, "{steps}");
        assert_eq!(inbox.badge(false), 0, "{steps}");
    }
}

#[test]
fn opening_returns_the_terminal_and_marks_it_read() {
    let mut inbox = Inbox::default();
    blocked(&mut inbox, "t7", 1);
    let id = first_id(&inbox);
    let opened = inbox.open(id).unwrap();
    assert_eq!(opened.terminal, "t7");
    assert_eq!(inbox.unread(), 0);
    assert!(inbox.open(999).is_none());
}

#[test]
fn mark_all_leaves_zero_unread() {
    let mut inbox = Inbox::default();
    blocked(&mut inbox, "t1", 1);
    inbox.raise("t2", Kind::Done, "aval", None, 2);
    inbox.mark_all_read();
    assert_eq!(inbox.view(3).unread, "0 sin leer");
    assert_eq!(inbox.badge(true), 0);
}

#[test]
fn the_list_keeps_200_and_drops_the_oldest() {
    let mut inbox = Inbox::default();
    for n in 0..205 {
        inbox.raise(&format!("t{n}"), Kind::Done, "aval", None, n);
    }
    assert_eq!(inbox.len(), 200);
    assert!(inbox.view(300).fresh.iter().all(|r| r.id >= 5));
}

#[test]
fn a_panel_seen_by_ui_ls_and_ui_shown_is_one_notice() {
    let mut inbox = Inbox::default();
    inbox.panel("u1", 1, "aval", Some("Pregunta".into()), false, 5);
    inbox.panel("u1", 1, "aval", Some("Pregunta".into()), false, 6);
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox.unread(), 1);
}

#[test]
fn an_answered_panel_raises_nothing_and_clears_its_notice() {
    let mut inbox = Inbox::default();
    inbox.panel("u1", 1, "aval", None, true, 5);
    assert_eq!(inbox.len(), 0);
    inbox.panel("u2", 1, "aval", None, false, 5);
    inbox.panel("u2", 1, "aval", None, true, 6);
    assert_eq!(inbox.unread(), 0);
}

#[test]
fn a_new_panel_revision_after_read_is_unread_again() {
    let mut inbox = Inbox::default();
    inbox.panel("u1", 1, "aval", None, false, 5);
    inbox.mark_all_read();
    inbox.panel("u1", 2, "aval", None, false, 9);
    assert_eq!(inbox.unread(), 1);
    assert_eq!(inbox.len(), 1);
}

#[test]
fn a_gone_terminal_drops_only_its_read_or_cleared_notices() {
    let mut inbox = Inbox::default();
    blocked(&mut inbox, "t1", 1);
    inbox.terminal_gone("t1");
    assert_eq!(inbox.len(), 1);
    inbox.mark_all_read();
    inbox.terminal_gone("t1");
    assert_eq!(inbox.len(), 0);
}

#[test]
fn a_reconnect_adds_one_notice_with_the_counts() {
    let mut inbox = Inbox::default();
    inbox.connected(4, 9, 1);
    inbox.connected(4, 9, 2);
    assert_eq!(inbox.len(), 2);
    let row = &inbox.view(2).fresh[0];
    assert_eq!(row.title, "Conectado a aval");
    assert_eq!(
        row.sub.as_deref(),
        Some("Se recuperaron 4 espacios y 9 paneles")
    );
}

#[test]
fn the_menu_lists_newest_first_then_the_read_ones() {
    let mut inbox = Inbox::default();
    blocked(&mut inbox, "t1", 0);
    inbox.raise("t2", Kind::Done, "aval", None, 100);
    inbox.mark_all_read();
    inbox.raise("t3", Kind::Error, "aval-desktop", None, 200);
    inbox.raise("t4", Kind::Blocked, "site", None, 300);
    let v = inbox.view(360);
    assert_eq!(v.title, "Avisos");
    assert_eq!(v.unread, "2 sin leer");
    assert_eq!(v.previous, "Anteriores");
    let fresh: Vec<_> = v.fresh.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(
        fresh,
        [
            "Un agente te espera en site",
            "Fallaron los tests en aval-desktop"
        ]
    );
    assert_eq!(v.fresh[0].age, "hace 1 min");
    let older: Vec<_> = v.older.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(
        older,
        ["Un agente terminó en aval", "Un agente te espera en aval"]
    );
    assert_eq!(v.older[1].age, "hace 6 min");
    assert_eq!(inbox.view(7300).older[0].age, "hace 2 h");
}

#[test]
fn an_empty_inbox_says_so_and_has_no_badge() {
    let inbox = Inbox::default();
    let v = inbox.view(0);
    assert_eq!(v.empty.as_deref(), Some("Sin avisos"));
    assert_eq!(inbox.badge(true), 0);
}

#[test]
fn the_list_round_trips_and_a_bad_file_gives_an_empty_inbox() {
    let mut inbox = Inbox::default();
    blocked(&mut inbox, "t1", 1);
    inbox.raise("t2", Kind::Done, "aval", Some("9 archivos".into()), 2);
    assert_eq!(Inbox::from_json(Some(&inbox.to_json())), inbox);
    assert!(Inbox::from_json(Some("{nope")).is_empty());
    assert!(Inbox::from_json(None).is_empty());
}

mod watch {
    use aval_desktop_core::agents::State;
    use aval_desktop_core::inbox::{Inbox, Seen, Watch};

    fn seen(terminal: &str, state: State, since: u64) -> Seen {
        Seen {
            terminal: terminal.into(),
            state,
            since,
            place: "aval".into(),
            detail: None,
        }
    }

    fn step(inbox: &mut Inbox, watch: &mut Watch, roster: &[Seen], now: u64) {
        watch.observe(inbox, roster, now);
    }

    #[test]
    fn observe_reports_what_it_raised_and_nothing_twice() {
        use aval_desktop_core::inbox::Kind;
        let (mut inbox, mut watch) = (Inbox::default(), Watch::default());
        let first = watch.observe(&mut inbox, &[seen("t1", State::Blocked, 1)], 2);
        assert_eq!(first.len(), 1);
        assert_eq!(
            (first[0].kind, first[0].place.as_str()),
            (Kind::Blocked, "aval")
        );
        assert!(
            watch
                .observe(&mut inbox, &[seen("t1", State::Blocked, 1)], 3)
                .is_empty()
        );
        let done = watch.observe(&mut inbox, &[seen("t1", State::Done, 9)], 10);
        assert_eq!(done.len(), 1);
        assert_eq!(
            (done[0].kind, done[0].terminal.as_str()),
            (Kind::Done, "t1")
        );
    }

    #[test]
    fn two_blocked_rosters_one_notice() {
        let (mut inbox, mut watch) = (Inbox::default(), Watch::default());
        step(&mut inbox, &mut watch, &[seen("t1", State::Blocked, 5)], 10);
        step(&mut inbox, &mut watch, &[seen("t1", State::Blocked, 5)], 20);
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox.unread(), 1);
        assert_eq!(inbox.view(20).fresh[0].times, None);
    }

    #[test]
    fn leaving_blocked_clears_the_notice_and_blocking_again_counts() {
        let (mut inbox, mut watch) = (Inbox::default(), Watch::default());
        step(&mut inbox, &mut watch, &[seen("t1", State::Blocked, 5)], 10);
        step(
            &mut inbox,
            &mut watch,
            &[seen("t1", State::Working, 15)],
            20,
        );
        assert_eq!(inbox.unread(), 0);
        step(
            &mut inbox,
            &mut watch,
            &[seen("t1", State::Blocked, 25)],
            30,
        );
        assert_eq!(inbox.view(30).fresh[0].times.as_deref(), Some("2 veces"));
    }

    #[test]
    fn a_read_blocked_notice_is_not_raised_again_while_the_agent_stays_blocked() {
        let (mut inbox, mut watch) = (Inbox::default(), Watch::default());
        let roster = [seen("t1", State::Blocked, 5)];
        step(&mut inbox, &mut watch, &roster, 10);
        inbox.mark_all_read();
        step(&mut inbox, &mut watch, &roster, 20);
        assert_eq!(inbox.unread(), 0);
        assert_eq!(inbox.view(20).older[0].times, None);
    }

    #[test]
    fn done_raises_once_and_a_later_roster_does_not_count_it_again() {
        let (mut inbox, mut watch) = (Inbox::default(), Watch::default());
        step(&mut inbox, &mut watch, &[seen("t1", State::Working, 1)], 2);
        let done = [seen("t1", State::Done, 8)];
        step(&mut inbox, &mut watch, &done, 9);
        assert_eq!(inbox.unread(), 1);
        inbox.mark_all_read();
        step(&mut inbox, &mut watch, &done, 30);
        assert_eq!(inbox.unread(), 0, "the same state is not news");
        step(&mut inbox, &mut watch, &[seen("t1", State::Error, 40)], 41);
        assert_eq!(inbox.unread(), 1);
    }

    #[test]
    fn a_terminal_first_seen_done_raises_nothing() {
        let (mut inbox, mut watch) = (Inbox::default(), Watch::default());
        step(&mut inbox, &mut watch, &[seen("t1", State::Done, 1)], 2);
        assert!(inbox.is_empty());
    }

    #[test]
    fn a_terminal_that_leaves_the_roster_drops_what_is_read_and_clears_blocked() {
        let (mut inbox, mut watch) = (Inbox::default(), Watch::default());
        step(
            &mut inbox,
            &mut watch,
            &[seen("t1", State::Blocked, 1), seen("t2", State::Working, 1)],
            2,
        );
        step(
            &mut inbox,
            &mut watch,
            &[seen("t1", State::Blocked, 1), seen("t2", State::Done, 5)],
            6,
        );
        assert_eq!(inbox.unread(), 2);
        step(&mut inbox, &mut watch, &[], 9);
        assert_eq!(inbox.unread(), 1, "blocked goes, the unread done stays");
        inbox.mark_all_read();
        step(&mut inbox, &mut watch, &[], 10);
        assert_eq!(inbox.len(), 0, "read and gone: dropped");
    }

    #[test]
    fn a_notice_of_a_terminal_never_seen_is_left_alone() {
        let (mut inbox, mut watch) = (Inbox::default(), Watch::default());
        step(&mut inbox, &mut watch, &[seen("t9", State::Blocked, 1)], 2);
        let mut restarted = Watch::default();
        step(&mut inbox, &mut restarted, &[], 5);
        assert_eq!(inbox.unread(), 1, "an empty first roster proves nothing");
        step(
            &mut inbox,
            &mut restarted,
            &[seen("t9", State::Working, 6)],
            7,
        );
        assert_eq!(
            inbox.unread(),
            0,
            "a present terminal that is not blocked is proof"
        );
    }
}

mod toasts {
    use aval_desktop_core::inbox::{TOAST_MS, Toast, ToastIcon, Toasts};

    fn plain(title: &str) -> Toast {
        Toast::new(ToastIcon::Info, title)
    }

    fn titles(toasts: &Toasts) -> Vec<&str> {
        toasts.items().iter().map(|t| t.title.as_str()).collect()
    }

    #[test]
    fn a_fourth_toast_drops_the_oldest_at_once() {
        let mut toasts = Toasts::default();
        for (i, title) in ["a", "b", "c"].into_iter().enumerate() {
            toasts.push(plain(title), i as u64);
        }
        assert_eq!(titles(&toasts), ["a", "b", "c"]);
        toasts.push(plain("d"), 3);
        assert_eq!(
            titles(&toasts),
            ["b", "c", "d"],
            "newest last, at the bottom"
        );
    }

    #[test]
    fn a_toast_ends_after_six_seconds() {
        let mut toasts = Toasts::default();
        toasts.push(plain("a"), 1_000);
        assert_eq!(TOAST_MS, 6_000);
        toasts.tick(1_000 + TOAST_MS - 1);
        assert_eq!(toasts.items().len(), 1);
        toasts.tick(1_000 + TOAST_MS);
        assert!(toasts.items().is_empty());
    }

    #[test]
    fn hover_pauses_the_timer_and_leaving_resumes_with_the_time_left() {
        let mut toasts = Toasts::default();
        let id = toasts.push(plain("a"), 0);
        toasts.hover(id, true, 4_000);
        toasts.tick(60_000);
        assert_eq!(
            toasts.items().len(),
            1,
            "paused for as long as the pointer is on it"
        );
        toasts.hover(id, false, 60_000);
        assert_eq!(toasts.next_due(), Some(62_000), "2 s were left");
        toasts.tick(61_999);
        assert_eq!(toasts.items().len(), 1);
        toasts.tick(62_000);
        assert!(toasts.items().is_empty());
    }

    #[test]
    fn a_sticky_toast_stays_until_it_is_dismissed() {
        let mut toasts = Toasts::default();
        let id = toasts.push(plain("a").sticky(), 0);
        toasts.tick(1_000_000);
        assert_eq!(toasts.items().len(), 1);
        assert_eq!(toasts.next_due(), None);
        toasts.dismiss(id);
        assert!(toasts.items().is_empty());
    }

    #[test]
    fn dismissing_an_unknown_toast_changes_nothing() {
        let mut toasts = Toasts::default();
        toasts.push(plain("a"), 0);
        toasts.dismiss(99);
        assert_eq!(toasts.items().len(), 1);
    }
}
