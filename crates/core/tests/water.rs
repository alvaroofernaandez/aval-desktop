use aval_desktop_core::water::{Event, MIN_MS, Scheduler, in_quiet_hours, parse_hhmm};

const M: u64 = MIN_MS;

#[test]
fn due_time_is_last_close_plus_interval() {
    let mut s = Scheduler::new(10 * M, 45);
    assert_eq!(s.due_at(), 55 * M, "from app start");
    s.close(100 * M);
    assert_eq!(s.due_at(), 145 * M, "from the last close");
    s.set_interval(30);
    assert_eq!(s.due_at(), 130 * M);
}

#[test]
fn nothing_shows_before_it_is_due() {
    let mut s = Scheduler::new(0, 45);
    assert_eq!(s.tick(45 * M - 1, false, false, true), Event::Idle);
    assert_eq!(s.tick(45 * M, false, false, true), Event::Show);
    assert_eq!(
        s.tick(46 * M, false, false, true),
        Event::Idle,
        "shown once"
    );
}

#[test]
fn quiet_hours_cross_midnight() {
    let (start, end) = (parse_hhmm("22:00").unwrap(), parse_hhmm("07:30").unwrap());
    assert!(in_quiet_hours(parse_hhmm("23:59").unwrap(), start, end));
    assert!(in_quiet_hours(0, start, end));
    assert!(in_quiet_hours(parse_hhmm("07:29").unwrap(), start, end));
    assert!(!in_quiet_hours(parse_hhmm("07:30").unwrap(), start, end));
    assert!(!in_quiet_hours(parse_hhmm("12:00").unwrap(), start, end));
    assert!(in_quiet_hours(parse_hhmm("22:00").unwrap(), start, end));
    assert!(in_quiet_hours(13 * 60, 12 * 60, 14 * 60), "same-day range");
    assert!(!in_quiet_hours(14 * 60, 12 * 60, 14 * 60));
    assert!(!in_quiet_hours(5, 600, 600), "empty range");
}

#[test]
fn parse_hhmm_rejects_bad_text() {
    assert_eq!(parse_hhmm("07:05"), Some(425));
    for bad in ["", "7", "24:00", "12:60", "ab:cd", "12:30:00"] {
        assert_eq!(parse_hhmm(bad), None, "{bad}");
    }
}

#[test]
fn quiet_hours_drop_the_show_and_advance_one_interval() {
    let mut s = Scheduler::new(0, 45);
    assert_eq!(s.tick(45 * M, true, false, true), Event::Idle);
    assert_eq!(s.due_at(), 90 * M);
    assert_eq!(s.tick(90 * M, false, false, true), Event::Show);
}

#[test]
fn held_while_agent_blocked() {
    let mut s = Scheduler::new(0, 45);
    assert_eq!(s.tick(45 * M, false, true, true), Event::Held);
    assert!(s.is_held());
    assert_eq!(s.tick(50 * M, false, true, true), Event::Idle, "still held");
    assert_eq!(s.tick(52 * M, false, false, true), Event::Show, "at once");
    assert!(!s.is_held());
}

#[test]
fn wait_for_agent_off_ignores_blocked() {
    let mut s = Scheduler::new(0, 45);
    assert_eq!(s.tick(45 * M, false, true, false), Event::Show);
}

#[test]
fn quiet_hours_drop_a_held_reminder() {
    let mut s = Scheduler::new(0, 45);
    s.tick(45 * M, false, true, true);
    assert_eq!(s.tick(46 * M, true, true, true), Event::Idle);
    assert!(!s.is_held());
    assert_eq!(s.due_at(), 90 * M);
}

#[test]
fn snooze_rearms_in_15_min() {
    let mut s = Scheduler::new(0, 45);
    assert_eq!(s.tick(45 * M, false, false, true), Event::Show);
    s.snooze(46 * M);
    assert_eq!(s.due_at(), 61 * M);
    assert_eq!(s.tick(60 * M, false, false, true), Event::Idle);
    assert_eq!(s.tick(61 * M, false, false, true), Event::Show);
}

#[test]
fn show_now_keeps_schedule() {
    let mut s = Scheduler::new(0, 45);
    assert_eq!(s.show_now(), Event::Show);
    assert_eq!(s.due_at(), 45 * M);
    assert!(!s.is_held());
    assert_eq!(s.tick(45 * M, false, false, true), Event::Show);
}

#[test]
fn a_show_lasts_until_it_is_closed_or_snoozed() {
    let mut s = Scheduler::new(0, 45);
    assert!(!s.is_showing());
    s.tick(45 * M, false, false, true);
    assert!(s.is_showing());
    s.snooze(46 * M);
    assert!(!s.is_showing());
    s.tick(61 * M, false, false, true);
    assert!(s.is_showing());
    s.close(62 * M);
    assert!(!s.is_showing());
    assert_eq!(s.show_now(), Event::Show);
    assert!(!s.is_showing(), "a preview is not a show");
}
