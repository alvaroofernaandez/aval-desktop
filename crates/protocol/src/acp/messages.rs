//! JSON-RPC 2.0 lines of ACP: framing of what the client sends and reads.

use serde_json::{Value, json};

/// ACP protocol version the desktop speaks (observed: gemini-cli 0.34.0).
pub const PROTOCOL_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

/// One line from the agent side of the proxy.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Response {
        id: u64,
        outcome: Result<Value, RpcError>,
    },
    /// The agent asks the client something; `id` is echoed back untouched.
    Request {
        id: Value,
        method: String,
        params: Value,
    },
    Notification {
        method: String,
        params: Value,
    },
}

pub fn parse(line: &[u8]) -> Result<Incoming, String> {
    let v: Value = serde_json::from_slice(line).map_err(|e| e.to_string())?;
    let method = v.get("method").and_then(Value::as_str).map(str::to_string);
    let params = v.get("params").cloned().unwrap_or(Value::Null);
    match (method, v.get("id")) {
        (Some(method), Some(id)) => Ok(Incoming::Request {
            id: id.clone(),
            method,
            params,
        }),
        (Some(method), None) => Ok(Incoming::Notification { method, params }),
        (None, Some(id)) => {
            let id = id.as_u64().ok_or("response id is not a number")?;
            let outcome = match v.get("error") {
                Some(e) => Err(RpcError {
                    code: e.get("code").and_then(Value::as_i64).unwrap_or(0),
                    message: e
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                }),
                None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
            };
            Ok(Incoming::Response { id, outcome })
        }
        (None, None) => Err("line has neither method nor id".into()),
    }
}

pub fn request(id: u64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

pub fn notification(method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": method, "params": params})
}

pub fn response(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

pub fn error_response(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// The `initialize` answer (observed).
#[derive(Debug, Clone, PartialEq)]
pub struct Initialized {
    pub protocol_version: u64,
    pub load_session: bool,
}

pub fn initialized(result: &Value) -> Option<Initialized> {
    Some(Initialized {
        protocol_version: result.get("protocolVersion")?.as_u64()?,
        load_session: result["agentCapabilities"]["loadSession"]
            .as_bool()
            .unwrap_or(false),
    })
}

/// `_aval/relay` (tested: `TestProxy_NoticesTheRelay`).
#[derive(Debug, Clone, PartialEq)]
pub struct Relay {
    pub session_id: String,
    pub from: String,
    pub to: String,
    pub tokens: u64,
}

pub fn relay(line: &Incoming) -> Option<Relay> {
    let Incoming::Notification { method, params } = line else {
        return None;
    };
    if method != "_aval/relay" {
        return None;
    }
    let text = |k: &str| params.get(k)?.as_str().map(str::to_string);
    Some(Relay {
        session_id: text("sessionId")?,
        from: text("from")?,
        to: text("to")?,
        tokens: params.get("tokens")?.as_u64()?,
    })
}
