use openmoat_core::{CompiledPolicy, DEFAULT_POLICY, EvalContext, Policy, Verdict};
use serde_json::{Value, json};

use super::{glob_climb, reach_unknown};
use crate::Host;

/// A content search of each host that takes a name filter, as its hook
/// sends it: the host, its tool, the filter's key, and a payload whose
/// `input` key holds the tool's arguments.
fn searches() -> Vec<(Host, &'static str, Value, &'static str)> {
    let claude = json!({"hook_event_name": "PreToolUse", "session_id": "s", "cwd": "/h/p"});
    let mut cursor = claude.clone();
    cursor["hook_event_name"] = json!("preToolUse");
    cursor["workspace_roots"] = json!(["/h/p"]);
    let tool = |mut payload: Value, name: &str| {
        payload["tool_name"] = json!(name);
        payload["tool_input"] = json!({"pattern": "x", "path": "/h/p"});
        payload
    };
    let mut gemini = tool(claude.clone(), "grep_search");
    gemini["hook_event_name"] = json!("BeforeTool");
    gemini["tool_input"] = json!({"pattern": "x", "dir_path": "/h/p"});
    let mut hermes = tool(claude.clone(), "search_files");
    hermes["hook_event_name"] = json!("pre_tool_call");
    hermes["profile"] = json!("default");
    hermes["extra"] = json!({});
    let copilot = json!({
        "sessionId": "s", "timestamp": 1, "cwd": "/h/p", "toolName": "grep",
        "toolArgs": {"pattern": "x", "paths": ["/h/p/src", "/h/p"]},
    });
    let opencode = json!({
        "hook_event_name": "tool.execute.before", "tool": "grep", "sessionID": "s",
        "callID": "c", "directory": "/h/p", "worktree": "/h/p", "mcpServers": [],
        "platform": "darwin", "args": {"pattern": "x"},
    });
    let pi = json!({
        "hook_event_name": "tool_call", "toolName": "grep", "toolCallId": "c",
        "sessionId": "s", "cwd": "/h/p", "hasUI": true, "platform": "darwin",
        "input": {"pattern": "x"},
    });
    let antigravity = json!({
        "conversationId": "c", "workspacePaths": ["/h/p"], "transcriptPath": "/t",
        "artifactDirectoryPath": "/a", "modelName": "m", "lastUserInput": "go",
        "toolCall": {"name": "grep_search", "args": {"SearchPath": "/h/p", "Query": "x"}},
        "stepIdx": 3,
    });
    vec![
        (
            Host::ClaudeCode,
            "glob",
            tool(claude.clone(), "Grep"),
            "/tool_input",
        ),
        (
            Host::QwenCode,
            "glob",
            tool(claude, "grep_search"),
            "/tool_input",
        ),
        (Host::Cursor, "glob", tool(cursor, "Grep"), "/tool_input"),
        (Host::GeminiCli, "include_pattern", gemini, "/tool_input"),
        (Host::Hermes, "file_glob", hermes, "/tool_input"),
        (Host::CopilotCli, "glob", copilot, "/toolArgs"),
        (Host::OpenCode, "include", opencode, "/args"),
        (Host::Pi, "glob", pi, "/input"),
        (
            Host::AntigravityCli,
            "Includes",
            antigravity,
            "/toolCall/args",
        ),
    ]
}

/// A filter that may match a secret's file needs review and one that names a
/// `.env` is denied, in every host's content search, as in `rg -g`; any other filter
/// changes nothing.
#[test]
fn name_filters_that_may_match_a_secret() {
    let policy = Policy::parse(DEFAULT_POLICY).unwrap();
    let ctx = EvalContext {
        home: "/h".to_owned(),
        project: Some("/h/p".to_owned()),
        real_home: None,
        real_project: None,
        moved_dirs: Vec::new(),
        cwd: "/h/p".to_owned(),
        case_insensitive_paths: false,
    };
    let policy = CompiledPolicy::compile(&policy, &ctx).unwrap();
    for (host, key, payload, input) in searches() {
        let verdict = |filter: Option<&str>| {
            let mut payload = payload.clone();
            if let Some(filter) = filter {
                payload.pointer_mut(input).unwrap()[key] = json!(filter);
            }
            let request = host.parse_request(&payload.to_string()).unwrap();
            policy.decide(&request.action.unwrap()).verdict
        };
        assert_eq!(verdict(None), Verdict::Allow, "{host}");
        for filter in [
            "*.ts",
            "**/*.{ts,tsx}",
            "!.e*",
            "!*.pem",
            ".github/**",
            "src/**",
            "*.json",
            "*",
        ] {
            assert_eq!(verdict(Some(filter)), Verdict::Allow, "{host} {filter}");
        }
        for filter in [
            ".e*",
            "**/.en?",
            "{src/a,.e*}",
            ".E*",
            "*.{ts,env}",
            "id_r*",
            "*.pem",
            "certs/*.KEY",
            ".npm*",
            "*.local",
        ] {
            assert_eq!(verdict(Some(filter)), Verdict::Review, "{host} {filter}");
        }
        for filter in [".env", "**/.env*", "{.env,*.ts}"] {
            assert_eq!(verdict(Some(filter)), Verdict::Deny, "{host} {filter}");
        }
    }
}

/// A brace group with a separator, a `..` or a nested group, or a bracket
/// expression with a separator, reaches where no segment shows.
#[test]
fn groups_that_may_climb_are_unknown() {
    for pattern in [
        "{x/../..,y}/.ssh/*",
        "{..,x}/.ssh/*",
        "src/{a,{b,c}}/*",
        "a[/]b/*",
        "{a\\..\\..,b}",
        "~/{.config/../.ssh,x}/*",
    ] {
        assert!(reach_unknown(pattern), "{pattern}");
    }
    for pattern in [
        "src/**/*.{rs,toml}",
        "../x/*.rs",
        "*.[ch]",
        "{a,b}/c/*",
        "{.github,.gitlab}/*",
        "docs/[!.]*",
    ] {
        assert!(!reach_unknown(pattern), "{pattern}");
    }
}

/// A `..` after a wildcard undoes the directory the wildcard matched, and
/// `**` may match none, so the highest directory reachable is checked.
#[test]
fn glob_patterns_climb_through_wildcards() {
    for (pattern, reach) in [
        ("src/**/*.rs", None),
        ("../x/*.rs", Some("../x")),
        ("*/../../Users/me/.ssh/*", Some("../Users/me/.ssh")),
        ("**/../../.ssh/id_rsa", Some("../../.ssh/id_rsa")),
        ("{..,x}/.ssh/*", Some("../.ssh")),
        ("a*/../b/*", None),
        (
            "/p/*/../../Users/me/.ssh/id_rsa",
            Some("/Users/me/.ssh/id_rsa"),
        ),
        ("/../../etc/*", Some("/etc")),
        ("~/x/*/../../.ssh/*", Some("~/.ssh")),
        ("~/../other/*", Some("~/../other")),
        ("C:/p/*/../../x", Some("C:/x")),
        ("/p/src/*.rs", None),
    ] {
        assert_eq!(glob_climb(pattern).as_deref(), reach, "{pattern}");
    }
}
