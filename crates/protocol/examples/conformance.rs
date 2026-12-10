//! The client under test for core's conformance suite:
//! `aval ctl conformance --protocol 1 -- target/debug/examples/conformance`.
//! It plays one case file through the library and prints one JSON line per
//! step (aval's docs/core-protocol.md, Conformance).

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::Receiver;

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::types::PROTOCOL;
use serde_json::{Value, json};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("conformance adapter: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let var = |key: &str| env::var(key).map_err(|_| format!("{key} is not set"));
    let protocol = var("AVAL_CONFORMANCE_PROTOCOL")?;
    if protocol != PROTOCOL.to_string() {
        return Err(format!(
            "protocol {protocol}: this client speaks {PROTOCOL}"
        ));
    }
    let case_file = var("AVAL_CONFORMANCE_CASE_FILE")?;
    let text = fs::read_to_string(&case_file).map_err(|e| format!("{case_file}: {e}"))?;
    let case: Value = serde_json::from_str(&text).map_err(|e| format!("{case_file}: {e}"))?;

    let mut conn = match Connection::open(Path::new(&var("AVAL_CONFORMANCE_SOCKET")?)) {
        Ok(conn) => Some(conn),
        Err(err) => {
            let code = match &err {
                ClientError::Core(e) => e.code.as_str(),
                _ => "",
            };
            print(json!({"connect": "error", "code": code}));
            return Ok(());
        }
    };
    print(json!({"connect": "ok"}));

    let mut events: Option<Receiver<Value>> = None;
    let steps = case["client"].as_array().cloned().unwrap_or_default();
    for step in steps {
        if let Some(method) = step["call"].as_str() {
            let conn = conn.as_mut().ok_or("a call after events")?;
            let params = step.get("params").cloned().unwrap_or(json!({}));
            print(match conn.call_value(method, &params) {
                Ok(result) => json!({"result": result}),
                Err(ClientError::Core(e)) => {
                    json!({"error": {"code": e.code.as_str(), "message": e.message}})
                }
                Err(other) => return Err(format!("{method}: {other}")),
            });
        } else if let Some(n) = step["events"].as_u64() {
            if events.is_none() {
                events = conn.take().map(Connection::events);
            }
            let rx = events.as_ref().ok_or("events without a connection")?;
            for _ in 0..n {
                let event = rx.recv().map_err(|_| "the connection ended early")?;
                print(json!({ "event": event }));
            }
        } else {
            return Err(format!("unknown step {step}"));
        }
    }
    Ok(())
}

fn print(line: Value) {
    println!("{line}");
}
