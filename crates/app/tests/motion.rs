//! Motion tokens equal design/tokens.json and resolve to zero under reduced motion.

use std::time::Duration;

use aval_desktop::theme::motion::{
    APPEAR_RISE, ClockState, Easing, FADE, FADE_RISE, MOTION, POP_RISE, PULSE_FROM, PULSE_TO,
    Prefs, TICK_MS, caret_on, pulse,
};
use aval_desktop_core::settings::{Motion, ReduceMotion};
use serde_json::Value;

const TOKENS: &str = include_str!("../../../design/tokens.json");

/// tokens.json easing text as the table's `Easing`; no easing is CSS's `ease`.
fn css_easing(value: Option<&Value>) -> Easing {
    match value.and_then(Value::as_str) {
        None => Easing::Ease,
        Some("linear") => Easing::Linear,
        Some("steps(1,end)") => Easing::StepEnd,
        Some(css) => {
            let inner = css
                .strip_prefix("cubic-bezier(")
                .and_then(|c| c.strip_suffix(')'))
                .unwrap();
            let n: Vec<f32> = inner
                .split(',')
                .map(|v| v.trim().parse().unwrap())
                .collect();
            Easing::CubicBezier(n[0], n[1], n[2], n[3])
        }
    }
}

#[test]
fn every_token_equals_tokens_json() {
    let tokens: Value = serde_json::from_str(TOKENS).unwrap();
    let motion = tokens["motion"].as_object().unwrap();
    let timed: Vec<_> = motion
        .iter()
        .filter(|(_, v)| v.get("ms").is_some())
        .collect();
    let entries = MOTION.entries();
    assert_eq!(entries.len(), timed.len());
    for (key, value) in timed {
        let (_, token) = entries
            .iter()
            .find(|e| e.0 == key)
            .unwrap_or_else(|| panic!("motion.{key} missing"));
        assert_eq!(token.ms, value["ms"].as_u64().unwrap(), "motion.{key}.ms");
        assert_eq!(
            token.easing,
            css_easing(value.get("easing")),
            "motion.{key}.easing"
        );
    }
    assert_eq!(
        APPEAR_RISE,
        motion["appear"]["rise"].as_f64().unwrap() as f32
    );
    assert_eq!(POP_RISE, motion["pop"]["rise"].as_f64().unwrap() as f32);
    assert_eq!(PULSE_FROM, motion["pulse"]["from"].as_f64().unwrap() as f32);
    assert_eq!(PULSE_TO, motion["pulse"]["to"].as_f64().unwrap() as f32);
}

#[test]
fn reduced_motion_makes_every_token_zero() {
    for (key, token) in MOTION.entries() {
        assert_eq!(token.duration(true), Duration::ZERO, "motion.{key}");
        assert_eq!(
            token.duration(false),
            Duration::from_millis(token.ms),
            "motion.{key}"
        );
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.001
}

#[test]
fn easings_match_css() {
    for (key, token) in MOTION.entries() {
        assert!(
            near(token.easing.apply(0.0), 0.0) && near(token.easing.apply(1.0), 1.0),
            "motion.{key}"
        );
    }
    assert!(near(Easing::Linear.apply(0.5), 0.5));
    assert!(near(Easing::Ease.apply(0.5), 0.8024));
    assert!(near(MOTION.appear.easing.apply(0.5), 0.9614));
    assert!(near(MOTION.pop.easing.apply(0.6), 1.0241), "pop overshoots");
    assert!(near(Easing::StepEnd.apply(0.99), 0.0));
}

fn started() -> ClockState {
    let mut clock = ClockState::default();
    assert!(clock.touch(0, false), "the first element starts the clock");
    clock
}

#[test]
fn clock_stops_when_idle() {
    let mut clock = ClockState::default();
    assert!(!clock.running(), "no timer with nothing to animate");
    assert!(!clock.tick(TICK_MS), "a stopped clock does not tick on");
    let mut clock = started();
    assert!(clock.running());
    assert!(!clock.touch(10, false), "already running: no second timer");
    // An element drawn at every tick keeps it alive.
    for n in 1..=10 {
        assert!(clock.tick(n * TICK_MS), "tick {n}");
        clock.touch(n * TICK_MS + 1, false);
    }
    // Nothing is drawn any more: two ticks later it stops.
    let last = 10 * TICK_MS;
    assert!(clock.tick(last + TICK_MS));
    assert!(
        !clock.tick(last + 3 * TICK_MS),
        "idle for more than two ticks"
    );
    assert!(!clock.running());
    // Drawn again, it starts again.
    assert!(clock.touch(last + 500, false));
    assert!(clock.running());
}

#[test]
fn the_clock_reports_the_time_of_its_last_tick() {
    let mut clock = started();
    assert_eq!(clock.t_ms(), 0);
    clock.touch(30, false);
    clock.tick(33);
    assert_eq!(clock.t_ms(), 33);
}

#[test]
fn reduced_motion_yields_no_running_animation() {
    let mut clock = ClockState::default();
    assert!(
        !clock.touch(0, true),
        "reduced motion never starts the clock"
    );
    assert!(!clock.running());
    let prefs = Prefs::from_settings(&Motion::default(), true);
    assert!(prefs.reduce, "system follows the OS flag");
    assert_eq!(prefs.fade(), Duration::ZERO);
    assert!(!prefs.caret_blinks() && !prefs.logo_animates());
    for (key, token) in MOTION.entries() {
        assert_eq!(token.duration(prefs.reduce), Duration::ZERO, "motion.{key}");
    }
}

#[test]
fn the_switches_turn_one_motion_off_each() {
    let on = Prefs::from_settings(&Motion::default(), false);
    assert_eq!(on.fade(), Duration::from_millis(FADE.ms));
    assert!(on.caret_blinks() && on.logo_animates());
    let off = Motion {
        fades: false,
        cursor_blink: false,
        logo_animation: false,
        ..Motion::default()
    };
    let off = Prefs::from_settings(&off, false);
    assert!(!off.reduce);
    assert_eq!(off.fade(), Duration::ZERO);
    assert!(!off.caret_blinks() && !off.logo_animates());
    let never = Motion {
        reduce: ReduceMotion::Never,
        ..Motion::default()
    };
    assert!(!Prefs::from_settings(&never, true).reduce);
}

#[test]
fn the_toast_fade_is_the_toasts_board_not_appear() {
    assert_eq!((FADE.ms, FADE_RISE), (120, 8.0));
}

/// `path:line: text` of every `Animation::new(` under `root` whose duration is
/// not a token: a `Duration::from_*` or a bare number inside the call.
fn duration_literals(root: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for (n, line) in text.lines().enumerate() {
                    let Some((_, call)) = line.split_once("Animation::new(") else {
                        continue;
                    };
                    let literal = call.contains("Duration::from_")
                        || call.chars().next().is_some_and(|c| c.is_ascii_digit());
                    if literal {
                        found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                    }
                }
            }
        }
    }
    found.sort();
    found
}

#[test]
fn a_duration_literal_in_an_animation_is_found() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("a.rs"),
        "let a = Animation::new(Duration::from_millis(300));\nlet b = Animation::new(1000);\nlet ok = Animation::new(prefs.fade());\n",
    )
    .unwrap();
    assert_eq!(duration_literals(dir.path()).len(), 2);
}

#[test]
fn no_duration_literals() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let found = duration_literals(&src);
    assert!(found.is_empty(), "{found:#?}");
}

/// The `caret` token: one second, `steps(1, end)`: lit for the first half, dark for the second.
#[test]
fn caret_steps_on_then_off_over_one_second() {
    assert!(caret_on(0));
    assert!(caret_on(499));
    assert!(!caret_on(500));
    assert!(!caret_on(999));
    assert!(caret_on(1000), "the next period starts lit");
    assert!(!caret_on(1500));
}

/// The board's `av-pulse`: whole at both ends, `PULSE_FROM` in the middle.
#[test]
fn pulse_dips_in_the_middle_of_its_turn() {
    let turn = MOTION.pulse.ms;
    for (at, want) in [
        (Some(0), PULSE_TO),
        (Some(turn / 2), PULSE_FROM),
        (Some(turn), PULSE_TO),
        (None, PULSE_TO),
    ] {
        assert!((pulse(at) - want).abs() < 1e-3, "{at:?}: {}", pulse(at));
    }
}
