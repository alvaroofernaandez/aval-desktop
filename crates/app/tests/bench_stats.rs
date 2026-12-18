use std::time::{Duration, Instant};

use aval_desktop::bench::stats::{Report, cpu_percent, cpu_seconds, frame_gaps, mean, percentile};
use aval_desktop::bench::{Scenario, parse};
use serde_json::json;

#[test]
fn percentiles_are_nearest_rank_over_a_fixed_list() {
    let xs: Vec<f64> = (1..=100).map(f64::from).collect();
    assert_eq!(percentile(&xs, 50.0), Some(50.0));
    assert_eq!(percentile(&xs, 95.0), Some(95.0));
    assert_eq!(percentile(&xs, 99.0), Some(99.0));
    assert_eq!(percentile(&xs, 100.0), Some(100.0));
    assert_eq!(percentile(&[3.0, 1.0, 2.0], 50.0), Some(2.0));
    assert_eq!(percentile(&[], 50.0), None);
}

#[test]
fn a_gap_over_two_60_hz_frames_is_a_dropped_frame() {
    let t = Instant::now();
    let at = [0, 16, 33, 80, 96].map(|ms| t + Duration::from_millis(ms));
    let (gaps, dropped) = frame_gaps(&at);
    assert_eq!(gaps.len(), 4);
    assert_eq!(dropped, 1);
}

#[test]
fn the_report_has_every_fixed_field() {
    let report = Report::new("flood", "ms", &[4.0, 1.0, 3.0, 2.0])
        .with_meta(
            "abc1234",
            "2026-12-10T12:00:00Z",
            "Mac16,1, Apple M4, macOS 26.5.1",
        )
        .with_extra(json!({"fps": 60.0}));
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        json!({
            "scenario": "flood",
            "commit": "abc1234",
            "date": "2026-12-10T12:00:00Z",
            "machine": "Mac16,1, Apple M4, macOS 26.5.1",
            "unit": "ms",
            "samples": 4,
            "p50": 2.0,
            "p95": 4.0,
            "p99": 4.0,
            "max": 4.0,
            "extra": {"fps": 60.0},
        })
    );
}

#[test]
fn scenarios_that_exist_parse() {
    assert_eq!(parse("key-to-paint"), Ok(Scenario::KeyToPaint));
    assert_eq!(parse("flood"), Ok(Scenario::Flood));
    assert_eq!(parse("launch"), Ok(Scenario::Launch));
    assert_eq!(parse("palette-500"), Ok(Scenario::Palette500));
    assert_eq!(parse("diff-2000"), Ok(Scenario::Diff2000));
    assert_eq!(parse("idle"), Ok(Scenario::Idle));
    assert_eq!(parse("agent-event"), Ok(Scenario::AgentEvent));
    assert_eq!(parse("table-10000"), Ok(Scenario::Table10000));
    assert_eq!(Scenario::Table10000.name(), "table-10000");
    assert_eq!(Scenario::AgentEvent.name(), "agent-event");
    assert_eq!(Scenario::Idle.name(), "idle");
    assert_eq!(Scenario::Palette500.name(), "palette-500");
    assert_eq!(Scenario::Diff2000.name(), "diff-2000");
    assert_eq!(Scenario::KeyToPaint.name(), "key-to-paint");
}

#[test]
fn an_unknown_scenario_lists_the_rest() {
    let usage = parse("nope").unwrap_err();
    for name in [
        "key-to-paint",
        "flood",
        "launch",
        "palette-500",
        "diff-2000",
        "idle",
        "agent-event",
        "table-10000",
    ] {
        assert!(usage.contains(name), "{usage}");
    }
}

#[test]
fn ps_cpu_time_reads_as_seconds() {
    assert_eq!(cpu_seconds("0:01.23"), Some(1.23));
    assert_eq!(cpu_seconds("  12:03.50 "), Some(723.5));
    assert_eq!(cpu_seconds("1:02:03.00"), Some(3723.0));
    assert_eq!(cpu_seconds("1-02:03:04.50"), Some(93784.5));
    assert_eq!(cpu_seconds(""), None);
    assert_eq!(cpu_seconds("abc"), None);
}

#[test]
fn cpu_percent_is_the_time_used_over_the_time_elapsed() {
    // A quarter second of CPU in one second is 25 % of one core.
    assert_eq!(cpu_percent(10.0, 10.25, 1.0), Some(25.0));
    assert_eq!(cpu_percent(10.0, 10.0, 0.0), None, "no time elapsed");
    assert_eq!(mean(&[1.0, 2.0, 6.0]), Some(3.0));
    assert_eq!(mean(&[]), None);
}
