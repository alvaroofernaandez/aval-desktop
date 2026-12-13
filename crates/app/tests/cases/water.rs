//! Host cases for the water reminder (#26).

use super::*;
use aval_desktop_core::settings::Water;

const MIN: u64 = 60_000;

fn on() -> Water {
    Water {
        enabled: true,
        ..Water::default()
    }
}

fn enable(cx: &mut VisualTestAppContext, window: WindowHandle<FrameView>, settings: Water) {
    window
        .update(cx, |view, _, cx| view.set_water(settings, cx))
        .unwrap();
    cx.run_until_parked();
}

fn pass(cx: &mut VisualTestAppContext, d: Duration) {
    cx.advance_clock(d);
    cx.run_until_parked();
}

fn card(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Option<bool> {
    frame.read_with(cx, |v, _| v.water_card())
}

fn toasts(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Vec<(String, Option<String>)> {
    frame.read_with(cx, |v, _| {
        v.toasts()
            .iter()
            .map(|t| (t.title.clone(), t.sub.clone()))
            .collect()
    })
}

/// Due at the interval: the card plays 6 s, then the toast stays.
pub fn the_reminder_shows_the_card_then_the_toast_at_the_interval() {
    let (mut cx, window, frame) = open();
    enable(&mut cx, window, on());
    pass(&mut cx, Duration::from_millis(45 * MIN - 1_000));
    assert_eq!(card(&cx, &frame), None, "not yet");
    pass(&mut cx, Duration::from_secs(1));
    assert_eq!(card(&cx, &frame), Some(false));
    pass(&mut cx, Duration::from_secs(6));
    assert_eq!(card(&cx, &frame), None);
    assert_eq!(
        toasts(&cx, &frame),
        [(
            "Hora de beber agua".to_string(),
            Some("Último vaso hace 45 min".to_string())
        )]
    );
    assert_eq!(
        frame.read_with(&cx, |v, _| v.inbox().len()),
        0,
        "not in the bell"
    );
}

/// Off by default and when switched off: nothing shows.
pub fn a_disabled_reminder_never_shows() {
    let (mut cx, window, frame) = open();
    pass(&mut cx, Duration::from_millis(100 * MIN));
    assert_eq!(card(&cx, &frame), None);
    enable(&mut cx, window, on());
    enable(&mut cx, window, Water::default());
    pass(&mut cx, Duration::from_millis(100 * MIN));
    assert_eq!(card(&cx, &frame), None);
    assert!(toasts(&cx, &frame).is_empty());
}

/// A blocked agent holds it; answering shows it at once.
pub fn a_blocked_agent_holds_the_reminder_until_it_resolves() {
    let (mut cx, window, frame) = open();
    feed(&mut cx, window, ready(&[("main.t1", Live::Blocked)]));
    enable(&mut cx, window, on());
    pass(&mut cx, Duration::from_millis(45 * MIN));
    assert!(frame.read_with(&cx, |v, _| v.water_held()));
    assert_eq!(card(&cx, &frame), None);
    feed(&mut cx, window, ready(&[("main.t1", Live::Working)]));
    assert!(!frame.read_with(&cx, |v, _| v.water_held()));
    assert_eq!(card(&cx, &frame), Some(false), "at once");
}

/// Without `wait_for_agent` the blocked agent changes nothing.
pub fn without_wait_for_agent_a_blocked_agent_does_not_hold_it() {
    let (mut cx, window, frame) = open();
    feed(&mut cx, window, ready(&[("main.t1", Live::Blocked)]));
    enable(
        &mut cx,
        window,
        Water {
            wait_for_agent: false,
            ..on()
        },
    );
    pass(&mut cx, Duration::from_millis(45 * MIN));
    assert_eq!(card(&cx, &frame), Some(false));
}

/// "Cerrar" counts the next one from the close.
pub fn closing_the_toast_counts_the_interval_from_the_close() {
    let (mut cx, window, frame) = open();
    enable(&mut cx, window, on());
    pass(&mut cx, Duration::from_millis(45 * MIN + 6_000));
    let id = frame.read_with(&cx, |v, _| v.toasts()[0].id);
    pass(&mut cx, Duration::from_secs(60));
    window
        .update(&mut cx, |v, _, cx| v.close_toast(id, cx))
        .unwrap();
    cx.run_until_parked();
    let due = frame.read_with(&cx, |v, _| v.water_due_at());
    assert!(toasts(&cx, &frame).is_empty());
    // Counted from the close, which came after the show, not from the show.
    assert!(due - 45 * MIN > 45 * MIN + 6_000, "{due}");
}

/// "Posponer 15 min" re-arms the full show 15 min later.
pub fn snoozing_rearms_the_full_show_in_fifteen_minutes() {
    let (mut cx, window, frame) = open();
    enable(&mut cx, window, on());
    pass(&mut cx, Duration::from_millis(45 * MIN + 6_000));
    let id = frame.read_with(&cx, |v, _| v.toasts()[0].id);
    window
        .update(&mut cx, |v, _, cx| v.act_toast(id, cx))
        .unwrap();
    cx.run_until_parked();
    assert!(toasts(&cx, &frame).is_empty());
    pass(&mut cx, Duration::from_millis(15 * MIN - 1_000));
    assert_eq!(card(&cx, &frame), None);
    pass(&mut cx, Duration::from_secs(1));
    assert_eq!(card(&cx, &frame), Some(false));
}

/// "Verlo ahora" plays one show and leaves the schedule alone.
pub fn show_now_plays_once_and_keeps_the_schedule() {
    let (mut cx, window, frame) = open();
    window
        .update(&mut cx, |v, _, cx| v.show_water_now(cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(card(&cx, &frame), Some(true));
    let due = frame.read_with(&cx, |v, _| v.water_due_at());
    pass(&mut cx, Duration::from_secs(6));
    assert_eq!(toasts(&cx, &frame).len(), 1);
    let id = frame.read_with(&cx, |v, _| v.toasts()[0].id);
    window
        .update(&mut cx, |v, _, cx| v.close_toast(id, cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(frame.read_with(&cx, |v, _| v.water_due_at()), due);
}

/// Quiet hours drop a due reminder and the schedule moves one interval.
pub fn quiet_hours_drop_the_reminder_and_advance_one_interval() {
    let (mut cx, window, frame) = open();
    // Local time 23:30, quiet from 22:00 to 07:00.
    frame.update(&mut cx, |v, _| {
        v.set_quiet_hours(Some((22 * 60, 7 * 60)), || 23 * 60 + 30)
    });
    enable(&mut cx, window, on());
    pass(&mut cx, Duration::from_millis(45 * MIN));
    assert_eq!(card(&cx, &frame), None);
    assert_eq!(frame.read_with(&cx, |v, _| v.water_due_at()), 90 * MIN);
}

/// Reduced motion draws no drops; otherwise there are drops in flight.
pub fn reduced_motion_renders_no_drops() {
    use aval_desktop::theme::motion::Prefs;
    use aval_desktop_core::settings::{Motion, ReduceMotion};
    let (mut cx, _window, frame) = open();
    cx.update(|cx| {
        let on = Motion {
            reduce: ReduceMotion::Never,
            ..Motion::default()
        };
        Prefs::apply(&on, cx);
    });
    assert!(frame.read_with(&cx, |v, c| v.water_drop_count(c)) > 0);
    cx.update(|cx| {
        let off = Motion {
            reduce: ReduceMotion::Always,
            ..Motion::default()
        };
        Prefs::apply(&off, cx);
    });
    assert_eq!(frame.read_with(&cx, |v, c| v.water_drop_count(c)), 0);
}
