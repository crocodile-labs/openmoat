//! `openmoat mcp serve`: OpenMoat's own MCP server, over stdio (ADR-166).
//!
//! An agent host starts it from the agent's MCP configuration, and the agent
//! asks it about the policy before it acts ([`tools`]). It reads only what
//! `openmoat policy check` reads, the policy an agent may read anyway: never
//! the audit log, approvals, pins or decoys, and it writes nothing.
//!
//! It speaks both revisions of the protocol the gateway speaks (ADR-114): a
//! 2025 `initialize` handshake, and under MCP 2026-07-28 `server/discover`
//! and a `resultType` and `serverInfo` on every result of a request that
//! names that revision in its `_meta`. Batches are not read (2025-06-18
//! removed them); responses and notifications get no answer.

use std::io::{self, BufReader, Write as _};

use anyhow::{Context as _, Result};
use serde_json::{Map, Value, json};

use crate::exit::Code;
use crate::mcp::relay::{PROTOCOL_VERSION, frame, written};
use crate::mcp::tools::surface::SERVER_INFO;

mod tools;

/// The name this server gives itself, and the name an agent's configuration
/// gives it in the documented setup.
const NAME: &str = "openmoat";
/// The 2025 revisions `initialize` accepts as asked; any other gets the first.
const LEGACY_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// The revision of `server/discover`.
const MODERN_VERSION: &str = "2026-07-28";
/// What the agent is told the server is for.
const INSTRUCTIONS: &str = "Ask OpenMoat whether the policy allows a call before you make it \
    (`check_call`), and which rules it has (`list_rules`, `explain_rule`). Answers come from \
    the policy only: the call itself is still decided when you make it.";

/// JSON-RPC "parse error".
const PARSE_ERROR: i64 = -32700;
/// JSON-RPC "invalid request".
const INVALID_REQUEST: i64 = -32600;
/// JSON-RPC "method not found".
const METHOD_NOT_FOUND: i64 = -32601;
/// JSON-RPC "invalid params".
const INVALID_PARAMS: i64 = -32602;

pub fn run() -> Result<Code> {
    let mut input = BufReader::new(io::stdin().lock());
    let mut out = io::stdout().lock();
    while let Some(line) = frame::read_line(&mut input)? {
        if let Some(answer) = answer(&line) {
            writeln!(out, "{}", written(&answer)).context("writing to the agent")?;
            out.flush().context("writing to the agent")?;
        }
    }
    Ok(Code::Ok)
}

/// The answer to one line, if it gets one.
fn answer(line: &str) -> Option<Value> {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Some(error(&Value::Null, PARSE_ERROR, "not JSON"));
    };
    let Value::Object(message) = message else {
        return Some(error(
            &Value::Null,
            INVALID_REQUEST,
            "not one JSON-RPC message",
        ));
    };
    let id = message.get("id").filter(|id| !id.is_null())?;
    if !(id.is_string() || id.is_number()) {
        return Some(error(
            id,
            INVALID_REQUEST,
            "an id must be a string or a number",
        ));
    }
    let Some(Value::String(method)) = message.get("method") else {
        // A response: this server asks nothing, so it answers none.
        return None;
    };
    let params = message.get("params");
    let modern = params
        .and_then(|p| p.pointer("/_meta"))
        .and_then(|m| m.get(PROTOCOL_VERSION))
        .is_some();
    let result = match method.as_str() {
        "initialize" => initialize(params),
        "server/discover" => discover(),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools::list()}),
        "tools/call" => match tools::call(params) {
            Ok(result) => result,
            Err(why) => return Some(error(id, INVALID_PARAMS, &why)),
        },
        _ => {
            return Some(error(
                id,
                METHOD_NOT_FOUND,
                &format!("no method `{method}`"),
            ));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": stamped(result, modern)}))
}

fn initialize(params: Option<&Value>) -> Value {
    let asked = params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(Value::as_str);
    let version = asked
        .and_then(|v| LEGACY_VERSIONS.into_iter().find(|known| *known == v))
        .unwrap_or(LEGACY_VERSIONS[0]);
    json!({"protocolVersion": version, "capabilities": {"tools": {}},
        "serverInfo": server_info(), "instructions": INSTRUCTIONS})
}

fn discover() -> Value {
    json!({"supportedVersions": [MODERN_VERSION], "capabilities": {"tools": {}},
        "instructions": INSTRUCTIONS})
}

fn server_info() -> Value {
    json!({"name": NAME, "version": env!("CARGO_PKG_VERSION")})
}

/// `result` as 2026-07-28 gives it, when the request spoke that revision.
fn stamped(mut result: Value, modern: bool) -> Value {
    if modern && let Value::Object(fields) = &mut result {
        fields.insert("resultType".to_owned(), json!("complete"));
        let meta = fields
            .entry("_meta")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(meta) = meta {
            meta.insert(SERVER_INFO.to_owned(), server_info());
        }
    }
    result
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

#[cfg(test)]
mod tests;
