//! Motion tokens equal design/tokens.json and resolve to zero under reduced motion.

use std::time::Duration;

use aval_desktop::theme::motion::{
    APPEAR_RISE, Easing, MOTION, POP_RISE, PULSE_FROM, PULSE_TO, should_reduce,
};
use aval_desktop_core::settings::ReduceMotion;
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

#[test]
fn the_setting_decides_and_system_follows_the_os() {
    assert!(should_reduce(ReduceMotion::System, true));
    assert!(!should_reduce(ReduceMotion::System, false));
    assert!(should_reduce(ReduceMotion::Always, false));
    assert!(!should_reduce(ReduceMotion::Never, true));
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
