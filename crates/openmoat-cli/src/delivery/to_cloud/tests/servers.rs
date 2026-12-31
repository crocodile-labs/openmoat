//! The MCP server a call names to Cloud (ADR-153 decision 6): nothing by
//! default, its keyed name with `identities`, its name with `share_names` too,
//! and that name is the one a policy rule matches.

use openmoat_core::{EvalContext, Policy, evaluate};
use openmoat_protocol::V1_0;

use super::*;
use crate::integrity::{self, HookPins};
use crate::mcp::pins::{Pins, ServerPin};

/// Accept `names` as Claude Code's MCP servers, in the lock.
fn pin(w: &World, names: &[&str]) {
    let mut lock = integrity::repin(&w.home, Path::new("/x/openmoat"), HookPins::Adopt).unwrap();
    let pins: Pins = names
        .iter()
        .map(|name| {
            let pin = ServerPin {
                host: Host::ClaudeCode.id().to_owned(),
                name: (*name).to_owned(),
                file: "/c/.mcp.json".to_owned(),
                digest: "00".to_owned(),
                shown: Value::Null,
                provenance: None,
            };
            (format!("/c/.mcp.json#/mcpServers/{name}"), pin)
        })
        .collect();
    lock.mcp_servers = Some(pins);
    lock.save(&w.home.lock_path()).unwrap();
}

/// What is sent of one call of the MCP tool `tool`: its `call`, and the
/// whole batch as text.
fn sent(w: &World, tool: &str, share: Share, receiver: Version) -> (Value, String) {
    let store = crate::audit_key::open_existing(&w.home).unwrap();
    let id = store
        .record(&NewEvent {
            host: Host::ClaudeCode.id(),
            session_id: SESSION,
            call_id: None,
            cwd: Some(&w.project),
            tool,
            action: Some(&Action::mcp(tool)),
            decision: &Decision::single(Verdict::Allow, "default.mcp", "ok"),
            latency_us: 1,
        })
        .unwrap();
    let records: Vec<Delivered> = store
        .export_after(AuditId(id.0 - 1), 1)
        .unwrap()
        .iter()
        .map(|e| Delivered::of(e, &openmoat_audit::KnownSecrets::default()).unwrap())
        .collect();
    let batch = send(w, share, true, receiver, &records);
    let call = batch["events"]["metadata_only"][0]["call"].clone();
    assert_eq!(call["tool_kind"], "mcp", "{batch}");
    (call, batch.to_string())
}

fn hash(name: &str) -> Value {
    serde_json::to_value(McpServerHash::of(&OrgKey::new(&[7; OrgKey::LEN]), name).unwrap()).unwrap()
}

fn share(groups: &[&str], names: bool) -> Share {
    Share::parse(groups.iter().copied(), names).unwrap()
}

#[test]
fn a_server_is_sent_as_a_hash_with_identities_and_by_name_only_with_names_too() {
    let w = world();
    let tool = "mcp__github__create_issue";
    let every_other = ["sessions", "taint", "usage", "team", "local_state"];
    for groups in [&[][..], &every_other] {
        let (call, raw) = sent(&w, tool, share(groups, false), V1_1);
        assert!(call.get("mcp_server").is_none(), "{call}");
        assert!(!raw.contains("github"), "{raw}");
    }

    let (call, raw) = sent(&w, tool, share(&["identities", "taint"], false), V1_1);
    assert_eq!(call["mcp_server"], hash("github"));
    assert!(call.get("names").is_none(), "{call}");
    assert!(!raw.contains("github"), "{raw}");

    let (call, raw) = sent(&w, tool, share(&["identities", "taint"], true), V1_1);
    assert_eq!(call["mcp_server"], hash("github"));
    assert_eq!(call["names"], serde_json::json!({"mcp_server": "github"}));
    assert_eq!(raw.matches("github").count(), 1, "{raw}");
    assert!(!raw.contains("create_issue"), "the tool's name: {raw}");
}

#[test]
fn a_cloud_that_reads_1_0_gets_neither() {
    let w = world();
    let (call, raw) = sent(
        &w,
        "mcp__github__create_issue",
        share(&["identities"], true),
        V1_0,
    );
    assert!(call.get("mcp_server").is_none() && call.get("names").is_none());
    assert!(!raw.contains("github"), "{raw}");
}

/// The name Cloud is given makes a deny rule that decides the call it came
/// from, and not another server's.
#[test]
fn a_deny_rule_on_the_sent_name_decides_that_call() {
    let w = world();
    pin(&w, &["team", "team__mirror", "acme/files"]);
    let ctx = EvalContext {
        home: "/h".to_owned(),
        project: None,
        real_home: None,
        real_project: None,
        moved_dirs: Vec::new(),
        cwd: "/h".to_owned(),
        case_insensitive_paths: false,
    };
    for (tool, server) in [
        ("mcp__team__send", "team"),
        ("mcp__team__mirror__send", "team__mirror"),
        ("mcp__acme/files__read", "acme/files"),
        // Not in the configuration: the part of the tool's name.
        ("mcp__claude_ai_Linear__list", "claude_ai_Linear"),
    ] {
        let (call, _) = sent(&w, tool, share(&["identities"], true), V1_1);
        assert_eq!(call["mcp_server"], hash(server), "{tool}");
        let name = call["names"]["mcp_server"].as_str().unwrap();
        assert_eq!(name, server);
        let policy = Policy::parse(&format!(
            "version: 1\ndefaults: {{ mcp: allow }}\ndeny:\n  - id: from-cloud\n    \
             mcp: ['mcp__{name}__*']\n"
        ))
        .unwrap();
        let decide = |tool: &str| evaluate(&policy, &ctx, &Action::mcp(tool)).unwrap();
        let denied = decide(tool);
        assert_eq!(denied.verdict, Verdict::Deny, "{tool}");
        assert!(denied.rules.iter().any(|r| r.contains("from-cloud")));
        assert_eq!(decide("mcp__other__send").verdict, Verdict::Allow);
    }
}

#[test]
fn a_name_the_protocol_refuses_or_no_rule_would_match_is_left_out() {
    let w = world();
    let long = "a".repeat(101);
    // Claude Code spells `my files` and `my.files` as `my_files` in tool names.
    pin(&w, &["my files", "my.docs"]);
    for (tool, server) in [
        (format!("mcp__{long}__read"), long.as_str()),
        ("mcp__../../etc__read".to_owned(), "../../etc"),
        ("mcp__a\u{202e}b\n__read".to_owned(), "a\u{202e}b\n"),
        ("mcp__*__read".to_owned(), "*"),
        ("mcp__my_files__read".to_owned(), "my files"),
        ("mcp__my_docs__read".to_owned(), "my.docs"),
    ] {
        let (call, raw) = sent(&w, &tool, share(&["identities"], true), V1_1);
        assert_eq!(call["mcp_server"], hash(server), "{tool:?}");
        assert!(call.get("names").is_none(), "{call}");
        assert!(!raw.contains(server), "{raw}");
    }
    // No server in the name: the name, which may be a tool's, stays here.
    for tool in ["mcp__send", "mcp____send", "send"] {
        let (call, _) = sent(&w, tool, share(&["identities"], true), V1_1);
        assert!(call.get("mcp_server").is_none() && call.get("names").is_none());
    }
}
