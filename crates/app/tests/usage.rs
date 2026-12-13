use std::fs;
use std::path::PathBuf;

use aval_desktop::features::usage::source::{Data, convert, from_core};
use aval_desktop::features::usage::state::{Model, Shown};
use aval_desktop_core::usage::Billing;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::usage_cli::parse_report;

const CORE: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@usage", "method": "usage"}}
{"send": {"id": "@usage", "result": [{"provider": "claude", "spend_usd": 0.42, "tokens": 1200, "window": "7d", "share_percent": 62, "limit_source": "status_line"}, {"provider": "gemini", "spend_usd": null, "tokens": 50, "window": "7d", "share_percent": null, "limit_source": "none"}]}}
"#;

fn report() -> aval_desktop_protocol::usage_cli::Report {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../protocol/tests/samples/aval-usage-day-api.json");
    parse_report(&fs::read_to_string(path).unwrap()).unwrap()
}

fn read_with_fake_core() -> Data {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![Script::parse("usage", CORE).unwrap()]).unwrap();
    let providers = from_core(core.socket()).unwrap();
    core.finish().unwrap();
    convert(&providers, &report(), "2026-12-08")
}

#[test]
fn core_and_cli_become_one_snapshot() {
    let data = read_with_fake_core();
    assert_eq!(data.billing, Billing::Api);
    assert_eq!(data.snapshot.providers.len(), 2);
    assert_eq!(data.snapshot.providers[1].share_percent, None);
    assert_eq!(data.snapshot.days.len(), 2);
    assert!(data.snapshot.block.is_some());
}

#[test]
fn error_keeps_last_data() {
    let mut model = Model::default();
    assert_eq!(model.shown(), Shown::Loading);
    model.begin(0);
    model.finish(Ok(read_with_fake_core()));
    let Shown::Ready(good) = model.shown() else {
        panic!("{:?}", model.shown());
    };
    model.begin(31_000);
    model.finish(Err("core gone".into()));
    assert_eq!(model.shown(), Shown::Failed(Some(good.clone())));
    model.begin(62_000);
    model.finish(Ok(read_with_fake_core()));
    assert_eq!(model.shown(), Shown::Ready(good));
}

#[test]
fn a_read_in_flight_blocks_the_next_and_the_rule_is_30s() {
    let mut model = Model::default();
    assert!(model.due(0));
    model.begin(1_000);
    assert!(!model.due(40_000), "a read is out");
    model.finish(Err("x".into()));
    assert!(!model.due(30_999));
    assert!(model.due(31_000));
}
