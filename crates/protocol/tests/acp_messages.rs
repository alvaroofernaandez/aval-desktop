use aval_desktop_protocol::acp::messages::*;
use serde_json::json;

#[test]
fn a_response_with_a_result_parses_by_id() {
    let got = parse(br#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s1"}}"#).unwrap();
    assert_eq!(
        got,
        Incoming::Response {
            id: 2,
            outcome: Ok(json!({"sessionId": "s1"}))
        }
    );
}

#[test]
fn an_error_response_keeps_code_and_message() {
    let got = parse(br#"{"jsonrpc":"2.0","id":3,"error":{"code":-32000,"message":"auth"}}"#);
    assert_eq!(
        got,
        Ok(Incoming::Response {
            id: 3,
            outcome: Err(RpcError {
                code: -32000,
                message: "auth".into()
            })
        })
    );
}

#[test]
fn an_agent_request_keeps_its_id_as_sent() {
    let got = parse(br#"{"jsonrpc":"2.0","id":"a-1","method":"fs/read_text_file","params":{}}"#);
    assert_eq!(
        got,
        Ok(Incoming::Request {
            id: json!("a-1"),
            method: "fs/read_text_file".into(),
            params: json!({})
        })
    );
}

#[test]
fn a_line_without_id_is_a_notification() {
    let got = parse(br#"{"jsonrpc":"2.0","method":"x","params":{"a":1}}"#);
    assert_eq!(
        got,
        Ok(Incoming::Notification {
            method: "x".into(),
            params: json!({"a": 1})
        })
    );
}

#[test]
fn a_notification_has_no_id_member() {
    let n = notification("session/cancel", json!({"sessionId": "s"}));
    assert_eq!(n["method"], "session/cancel");
    assert_eq!(n["jsonrpc"], "2.0");
    assert!(n.get("id").is_none());
}

#[test]
fn request_and_response_carry_their_ids() {
    assert_eq!(request(4, "m", json!({}))["id"], 4);
    assert_eq!(response(&json!("a-1"), json!({"ok": 1}))["id"], "a-1");
}

#[test]
fn initialize_answer_reads_version_and_load_session() {
    let r = json!({"protocolVersion": 1, "agentCapabilities": {"loadSession": true}});
    assert_eq!(
        initialized(&r),
        Some(Initialized {
            protocol_version: 1,
            load_session: true
        })
    );
}

#[test]
fn relay_reads_the_notification_and_ignores_others() {
    let n = Incoming::Notification {
        method: "_aval/relay".into(),
        params: json!({"sessionId": "c", "from": "a", "to": "b", "tokens": 84000}),
    };
    assert_eq!(
        relay(&n),
        Some(Relay {
            session_id: "c".into(),
            from: "a".into(),
            to: "b".into(),
            tokens: 84000
        })
    );
    let other = Incoming::Notification {
        method: "session/update".into(),
        params: json!({}),
    };
    assert_eq!(relay(&other), None);
}
