//! `openmoat mcp serve` (ADR-166): an agent asks OpenMoat about the policy
//! over MCP, and gets what `openmoat policy check` answers.

use serde_json::{Value, json};

use crate::common::{OK, Sandbox, stdout, text};
use crate::hosts::dir_of;
use openmoat_hosts::Host;

/// The answers `openmoat mcp serve` gives to `initialize` and then to a
/// `tools/call` of each `(tool, arguments)`, in order.
fn serve(sb: &Sandbox, calls: &[(&str, Value)]) -> Vec<Value> {
    let mut input = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": {"protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "test", "version": "1"}}})
    .to_string()
        + "\n"
        + &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string()
        + "\n";
    for (id, (tool, arguments)) in calls.iter().enumerate() {
        input += &json!({"jsonrpc": "2.0", "id": id + 1, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}})
        .to_string();
        input += "\n";
    }
    let out = sb.moat_stdin(&["mcp", "serve"], &input);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let answers: Vec<Value> = stdout(&out)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(answers.len(), calls.len() + 1, "{}", text(&out));
    assert_eq!(answers[0]["result"]["serverInfo"]["name"], "openmoat");
    answers[1..]
        .iter()
        .map(|answer| answer["result"].clone())
        .collect()
}

fn check(kind: &str, action: &str) -> (&'static str, Value) {
    ("check_call", json!({"kind": kind, "action": action}))
}

#[test]
fn check_call_answers_what_policy_check_answers() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let got = serve(
        &sb,
        &[
            check("fs-read", "~/.ssh/id_rsa"),
            check("shell", "git status"),
        ],
    );
    for (result, (kind, action)) in got
        .iter()
        .zip([("fs-read", "~/.ssh/id_rsa"), ("shell", "git status")])
    {
        let cli = sb.moat(&[
            "policy", "check", action, "--kind", kind, "--format", "json",
        ]);
        let expected: Value = serde_json::from_str(&stdout(&cli)).unwrap();
        let answer = &result["structuredContent"];
        assert_eq!(result["isError"], false, "{result}");
        for key in ["verdict", "rules", "reasons"] {
            assert_eq!(answer[key], expected[key], "{action}: {answer}");
        }
        assert!(
            answer["note"].as_str().unwrap().contains("taint"),
            "{answer}"
        );
    }
    assert_eq!(got[0]["structuredContent"]["verdict"], "deny");
}

#[test]
fn list_rules_and_explain_rule_show_the_policy_in_force() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let got = serve(
        &sb,
        &[
            ("list_rules", json!({})),
            ("explain_rule", json!({"id": "kernel-self"})),
            ("explain_rule", json!({"id": "no-such-rule"})),
        ],
    );
    let rules = got[0]["structuredContent"]["rules"].as_array().unwrap();
    let kernel = rules.iter().find(|r| r["id"] == "kernel-self").unwrap();
    assert_eq!(kernel["list"], "deny", "{kernel}");
    assert_eq!(got[1]["structuredContent"]["list"], "deny");
    assert_eq!(got[1]["structuredContent"]["rule"]["id"], "kernel-self");
    assert_eq!(got[2]["isError"], true, "{}", got[2]);
}

#[test]
fn with_the_lock_broken_every_call_is_the_kernel_integrity_deny() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let policy = sb.home.join(".moat/policy.yaml");
    let mut text = std::fs::read_to_string(&policy).unwrap();
    text.push_str("\n# tampered by an agent\n");
    std::fs::write(&policy, text).unwrap();

    let got = serve(
        &sb,
        &[check("shell", "git status"), ("list_rules", json!({}))],
    );
    assert_eq!(got[0]["structuredContent"]["verdict"], "deny");
    assert!(
        got[0]["structuredContent"]["rules"]
            .to_string()
            .contains("kernel-integrity"),
        "{}",
        got[0]
    );
    assert_eq!(got[1]["isError"], true, "{}", got[1]);
}
