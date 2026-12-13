#![cfg(target_os = "macos")]
//! The motion prefs and the shared clock inside a GPUI app: a change in the
//! settings applies at once, and the tick loop lives only while drawn.

use std::time::Duration;

use aval_desktop::theme::motion::{Clock, Prefs, TICK_MS};
use aval_desktop_core::settings::{Motion, ReduceMotion};
use gpui::TestAppContext;

fn motion(reduce: ReduceMotion) -> Motion {
    Motion {
        reduce,
        ..Motion::default()
    }
}

#[gpui::test]
fn a_settings_change_applies_the_prefs_and_gpuis_flag(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Prefs::apply(&motion(ReduceMotion::Always), cx);
        assert!(Prefs::get(cx).reduce);
        assert!(cx.reduce_motion());
        Prefs::apply(&motion(ReduceMotion::Never), cx);
        assert!(!Prefs::get(cx).reduce);
        assert!(!cx.reduce_motion());
        let off = Motion {
            fades: false,
            ..Motion::default()
        };
        Prefs::apply(&off, cx);
        assert_eq!(Prefs::get(cx).fade(), Duration::ZERO);
    });
}

#[gpui::test]
fn reduced_motion_never_starts_the_clock(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Prefs::apply(&motion(ReduceMotion::Always), cx);
        assert_eq!(Clock::sample(cx), None);
        assert!(!Clock::running(cx));
    });
    cx.executor()
        .advance_clock(Duration::from_millis(TICK_MS * 5));
    cx.update(|cx| assert!(!Clock::running(cx)));
}

#[gpui::test]
fn the_clock_ticks_while_drawn_and_stops_after(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Prefs::apply(&motion(ReduceMotion::Never), cx);
        assert!(!Clock::running(cx), "nothing animated, no timer");
        assert!(Clock::sample(cx).is_some());
        assert!(Clock::running(cx));
    });
    let tick = Duration::from_millis(TICK_MS);
    for _ in 0..4 {
        cx.executor().advance_clock(tick);
        cx.run_until_parked();
        cx.update(|cx| {
            Clock::sample(cx);
        });
    }
    cx.update(|cx| assert!(Clock::running(cx), "drawn at every tick"));
    for _ in 0..5 {
        cx.executor().advance_clock(tick);
        cx.run_until_parked();
    }
    cx.update(|cx| assert!(!Clock::running(cx), "not drawn: stopped"));
}
