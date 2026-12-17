use serde_json::{Value, json};

use super::*;

fn ask(message: &Value) -> Value {
    answer(&message.to_string()).unwrap()
}

fn request(method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params})
}

#[test]
fn initialize_keeps_a_known_revision_and_offers_the_newest_for_another() {
    let known = ask(&request(
        "initialize",
        &json!({"protocolVersion": "2025-06-18"}),
    ));
    assert_eq!(known["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(known["result"]["serverInfo"]["name"], NAME);
    assert!(known["result"]["capabilities"]["tools"].is_object());
    let unknown = ask(&request(
        "initialize",
        &json!({"protocolVersion": "1999-01-01"}),
    ));
    assert_eq!(unknown["result"]["protocolVersion"], LEGACY_VERSIONS[0]);
}

#[test]
fn a_2026_request_gets_a_complete_result_naming_the_server() {
    let meta = json!({"_meta": {PROTOCOL_VERSION: MODERN_VERSION}});
    let found = ask(&request("server/discover", &meta));
    assert_eq!(found["result"]["resultType"], "complete");
    assert_eq!(
        found["result"]["supportedVersions"],
        json!([MODERN_VERSION])
    );
    assert_eq!(found["result"]["_meta"][SERVER_INFO]["name"], NAME);
    let listed = ask(&request("tools/list", &meta));
    assert_eq!(listed["result"]["resultType"], "complete");
    let legacy = ask(&request("tools/list", &json!({})));
    assert!(legacy["result"].get("resultType").is_none(), "{legacy}");
}

#[test]
fn every_tool_is_read_only() {
    let listed = ask(&request("tools/list", &json!({})));
    let tools = listed["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    assert_eq!(names, ["check_call", "list_rules", "explain_rule"]);
    for tool in tools {
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{tool}");
        assert_eq!(tool["annotations"]["destructiveHint"], false, "{tool}");
    }
    let kinds = &tools[0]["inputSchema"]["properties"]["kind"]["enum"];
    assert_eq!(
        *kinds,
        json!(["shell", "fs-read", "fs-write", "net", "fetch", "mcp"])
    );
}

#[test]
fn bad_calls_are_invalid_params() {
    for params in [
        json!({}),
        json!({"name": "rm_rf"}),
        json!({"name": "check_call", "arguments": {"kind": "shell"}}),
        json!({"name": "check_call", "arguments": {"kind": "teleport", "action": "x"}}),
        json!({"name": "explain_rule", "arguments": {"id": 3}}),
    ] {
        let got = ask(&request("tools/call", &params));
        assert_eq!(got["error"]["code"], INVALID_PARAMS, "{params}: {got}");
    }
}

#[test]
fn what_is_not_a_request_is_answered_as_json_rpc_says() {
    assert_eq!(answer("{").unwrap()["error"]["code"], PARSE_ERROR);
    assert_eq!(ask(&json!([]))["error"]["code"], INVALID_REQUEST);
    let bad_id = ask(&json!({"jsonrpc": "2.0", "id": {}, "method": "ping"}));
    assert_eq!(bad_id["error"]["code"], INVALID_REQUEST);
    let unknown = ask(&request("resources/list", &json!({})));
    assert_eq!(unknown["error"]["code"], METHOD_NOT_FOUND);
    assert_eq!(ask(&request("ping", &json!({})))["result"], json!({}));
    // Notifications and responses get no answer.
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    assert!(answer(&initialized.to_string()).is_none());
    assert!(answer(&json!({"jsonrpc": "2.0", "id": 1, "result": {}}).to_string()).is_none());
}
