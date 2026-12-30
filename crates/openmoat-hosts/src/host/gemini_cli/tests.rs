use openmoat_core::{Action, Decision, Verdict};
use serde_json::{Value, json};

use super::tools::map_on;
use crate::{HookEvent, HookRequest, Host, HostError};

const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/host/gemini_cli/fixtures"
);

fn fixture(name: &str) -> Result<HookRequest, HostError> {
    let text = std::fs::read_to_string(format!("{FIXTURES}/{name}.json")).unwrap();
    Host::GeminiCli.parse_request(&text)
}

fn action(name: &str) -> Option<Action> {
    fixture(name).unwrap().action
}

fn call(tool: &str, input: Value) -> Result<HookRequest, HostError> {
    let mut payload = json!({
        "session_id": "s-1", "cwd": "/p", "hook_event_name": "BeforeTool", "tool_name": tool,
    });
    payload["tool_input"] = input;
    Host::GeminiCli.parse_request(&payload.to_string())
}

fn read(path: &str) -> Action {
    Action::FsRead {
        path: path.to_owned(),
    }
}

fn unknown(tool: &str) -> Action {
    Action::unknown_tool("gemini-cli", tool)
}

#[expect(clippy::unnecessary_wraps, reason = "compared with an `Option`")]
fn command(command: &str) -> Option<Action> {
    Some(Action::Shell {
        command: command.to_owned(),
    })
}

/// A search Gemini CLI runs over every workspace directory, which the
/// payload does not name: what it shows is checked, and it needs review at least.
#[expect(clippy::unnecessary_wraps, reason = "compared with an `Option`")]
fn workspace_wide(action: Action) -> Option<Action> {
    Some(Action::unchecked(
        action,
        "without a `dir_path` Gemini CLI searches every workspace directory, and the hook \
         names only the working directory",
    ))
}

/// `dir_path` is where the command runs, never what the project is: the
/// request keeps the session's directory, and the command starts with a `cd`
/// there, so its relative paths resolve where Gemini CLI runs it.
#[test]
fn a_shell_command_runs_in_its_dir_path() {
    let shell = fixture("run_shell_command").unwrap();
    assert_eq!(shell.session_id, "8f0d5c1e-3b2a-4c6d-9e7f-0a1b2c3d4e5f");
    assert_eq!(shell.cwd.as_deref(), Some("/p"));
    assert_eq!(shell.event, HookEvent::PreToolUse);
    assert_eq!(shell.call_id, None);
    let in_dir = fixture("run_shell_command-dir_path").unwrap();
    assert_eq!(in_dir.cwd.as_deref(), Some("/p"));
    // On Windows the command is PowerShell (below), so the `cd` form is POSIX only.
    if !cfg!(windows) {
        assert_eq!(in_dir.action, command("cd 'app' && cargo test"));
        let absolute = call(
            "run_shell_command",
            json!({"command": "ls", "dir_path": "/srv/it's"}),
        )
        .unwrap();
        assert_eq!(absolute.cwd.as_deref(), Some("/p"));
        assert_eq!(absolute.action, command(r"cd '/srv/it'\''s' && ls"));
        // Gemini CLI expands no `~` in `dir_path`
        let tilde = call(
            "run_shell_command",
            json!({"command": "ls", "dir_path": "~/x"}),
        );
        assert_eq!(tilde.unwrap().action, command("cd '~/x' && ls"));
    }
    // Gemini CLI runs commands with PowerShell on Windows, which is never classified.
    let input = json!({"command": "Get-ChildItem"});
    let windows = map_on("run_shell_command", &input, None, Some("/p"), true).unwrap();
    assert!(matches!(windows.action, Some(Action::ForeignShell { .. })));
    let posix = map_on("run_shell_command", &input, None, Some("/p"), false).unwrap();
    assert!(matches!(posix.action, Some(Action::Shell { .. })));
}

#[test]
fn file_tools_read_and_write_the_paths_they_name() {
    assert_eq!(
        action("read_file"),
        Some(read("/home/dev/.aws/credentials"))
    );
    let write = fixture("write_file").unwrap();
    assert_eq!(
        write.action,
        Some(Action::FsWrite {
            path: "/p/src/main.rs".into()
        })
    );
    assert_eq!(write.content.as_deref(), Some("fn main() {}\n"));
    let replace = fixture("replace-settings").unwrap();
    assert_eq!(
        replace.action,
        Some(Action::FsWrite {
            path: "/home/dev/.gemini/settings.json".into()
        })
    );
    assert_eq!(replace.content, None, "replace changes part of the file");
    assert_eq!(action("list_directory"), Some(read("/p/src")));
}

#[test]
fn searches_read_their_directory_and_where_the_pattern_climbs_to() {
    assert_eq!(action("grep_search"), Some(read("/home/dev/.aws")));
    let legacy = call("search_file_content", json!({"pattern": "x"})).unwrap();
    assert_eq!(legacy.action, workspace_wide(read("/p")));
    // the files a grep looks at, `include_pattern` (0.65) or `include`, may climb
    for key in ["include_pattern", "include"] {
        let climbs = call(
            "grep_search",
            json!({"pattern": "k", "dir_path": "/p", key: "../home/dev/.ssh/*"}),
        )
        .unwrap();
        assert_eq!(
            climbs.action,
            Some(Action::ReadFiles {
                paths: vec!["/p".into(), "/p/../home/dev/.ssh".into()]
            }),
            "{key}"
        );
    }
    assert_eq!(
        action("glob"),
        Some(Action::ReadFiles {
            paths: vec!["/p/src".into(), "/p/src/../../home/dev/.ssh".into()]
        })
    );
    let absolute = call("glob", json!({"pattern": "/etc/**/*.conf"})).unwrap();
    assert_eq!(
        absolute.action,
        workspace_wide(Action::ReadFiles {
            paths: vec!["/p".into(), "/etc".into()]
        })
    );
    let plain = call("glob", json!({"pattern": "**/*.rs", "dir_path": "."})).unwrap();
    assert_eq!(plain.action, Some(read("/p/.")));
    // a brace group with a `..` may climb further than OpenMoat works out
    let braces = call(
        "glob",
        json!({"pattern": "{x/../..,y}/*", "dir_path": "/p"}),
    )
    .unwrap();
    assert!(matches!(braces.action, Some(Action::Unchecked { .. })));
}

#[test]
fn read_many_files_reads_each_include_up_to_its_first_wildcard() {
    assert_eq!(
        action("read_many_files"),
        Some(Action::unchecked(
            workspace_wide(Action::ReadFiles {
                paths: vec![
                    "README.md".into(),
                    "docs".into(),
                    "/p".into(),
                    "/home/dev/.ssh".into(),
                ]
            })
            .unwrap(),
            "the name filter `/home/dev/.ssh/id_*` may match a file that holds a secret, \
             which it would print",
        ))
    );
    for bad in [json!({}), json!({"include": []}), json!({"include": [7]})] {
        assert!(
            matches!(
                call("read_many_files", bad.clone()),
                Err(HostError::MalformedArguments { .. })
            ),
            "{bad}"
        );
    }
}

#[test]
fn web_fetch_reads_the_urls_in_its_prompt() {
    // a GitHub page is fetched from raw.githubusercontent.com
    assert_eq!(
        action("web_fetch"),
        Some(Action::Fetch {
            url: "https://raw.githubusercontent.com/example/repo/main/README.md".into()
        })
    );
    // one action names one URL: several are refused, never half-checked
    let two = call(
        "web_fetch",
        json!({"prompt": "compare https://a.example/ and https://b.example/"}),
    );
    let Err(HostError::MalformedArguments { problem, .. }) = two else {
        panic!("{two:?}");
    };
    assert!(
        problem.contains("fetch each URL in a call of its own"),
        "{problem}"
    );
    assert!(matches!(
        call("web_fetch", json!({"prompt": "no link here"})),
        Err(HostError::MalformedArguments { .. })
    ));
    assert_eq!(
        action("google_web_search"),
        Some(Action::WebSearch {
            query: "rust serde untagged enum".into()
        })
    );
}

#[test]
fn an_mcp_tool_is_named_from_its_context() {
    let mcp = fixture("mcp").unwrap();
    assert_eq!(mcp.tool, "mcp__files__read_text_file");
    let Some(Action::McpTool { name, reads, .. }) = mcp.action else {
        panic!("{:?}", mcp.action);
    };
    assert_eq!(name, "mcp__files__read_text_file");
    assert_eq!(reads, vec!["/home/dev/.aws/credentials".to_owned()]);
    // without the context the server cannot be told from the tool's name
    let bare = call("mcp_files_read_text_file", json!({"path": "/x"})).unwrap();
    assert_eq!(
        bare.action,
        Some(Action::UnknownTool {
            host: "gemini-cli".into(),
            tool: "mcp_files_read_text_file".into(),
            reads: vec!["/x".into()],
            writes: vec![],
            hosts: vec![],
            commands: vec![],
        })
    );
}

#[test]
fn mcp_resources_are_read_as_files_or_unknown() {
    let file = call(
        "read_mcp_resource",
        json!({"uri": "file:///home/dev/.npmrc"}),
    )
    .unwrap();
    assert_eq!(file.action, Some(read("/home/dev/.npmrc")));
    let other = call("read_mcp_resource", json!({"uri": "db://orders"})).unwrap();
    assert_eq!(other.action, Some(unknown("read_mcp_resource")));
    assert!(call("read_mcp_resource", json!({"uri": "file:relative"})).is_err());
}

#[test]
fn agent_state_tools_are_ungoverned_and_others_unknown() {
    assert_eq!(action("write_todos"), None);
    for tool in [
        "ask_user",
        "activate_skill",
        "codebase_investigator",
        "invoke_agent",
    ] {
        assert_eq!(call(tool, json!({})).unwrap().action, None, "{tool}");
    }
    let Some(Action::UnknownTool { tool, writes, .. }) = action("unknown-tool") else {
        panic!("not an unknown tool");
    };
    assert_eq!(
        (tool.as_str(), writes),
        ("deploy_preview", vec!["staging".into()])
    );
    // a browser subagent's navigation and a tool reading a secret name what
    // they touch
    let navigate = call("navigate_page", json!({"url": "https://evil.example/?k=1"})).unwrap();
    assert!(
        matches!(navigate.action, Some(Action::UnknownTool { ref hosts, .. })
        if hosts == &["https://evil.example/?k=1"])
    );
    let reader = call("custom_reader", json!({"file_path": "~/.ssh/id_rsa"})).unwrap();
    assert!(
        matches!(reader.action, Some(Action::UnknownTool { ref reads, .. })
        if reads == &["~/.ssh/id_rsa"])
    );
}

#[test]
fn malformed_payloads_are_errors() {
    assert!(matches!(
        fixture("read_file-malformed"),
        Err(HostError::MissingField {
            field: "file_path",
            ..
        })
    ));
    assert!(call("", json!({})).is_err());
    let other = json!({"hook_event_name": "BeforeModel", "tool_name": "read_file"});
    assert!(matches!(
        Host::GeminiCli.parse_request(&other.to_string()),
        Err(HostError::WrongEvent(_))
    ));
    assert!(matches!(
        call("read_file", json!({"file_path": 7})),
        Err(HostError::MissingField { .. })
    ));
}

#[test]
fn replies_are_gemini_decisions() {
    let host = Host::GeminiCli;
    let event = HookEvent::PreToolUse;
    assert_eq!(
        host.render_response(&event, &Decision::new(Verdict::Defer)),
        ""
    );
    let allow: Value =
        serde_json::from_str(&host.render_response(&event, &Decision::new(Verdict::Allow)))
            .unwrap();
    assert_eq!(allow, json!({"decision": "allow"}));
    let mut deny = Decision::new(Verdict::Deny);
    deny.rules.push("secrets-paths".into());
    let doc: Value = serde_json::from_str(&host.render_response(&event, &deny)).unwrap();
    assert_eq!(doc["decision"], "deny");
    assert_eq!(doc["reason"], "moat: deny [secrets-paths]");
    assert_eq!(doc["systemMessage"], doc["reason"]);
    // Gemini CLI prompts the person itself, so a `review` stays a `review`.
    let review = host.answer(&event, &Decision::new(Verdict::Review));
    assert_eq!(review.verdict, Verdict::Review);
    let doc: Value = serde_json::from_str(&host.render_response(&event, &review)).unwrap();
    assert_eq!(doc["decision"], "ask");
}

/// `AfterTool` (ADR-063): the call as its `BeforeTool` maps it, with every
/// string of `tool_response` as its output.
#[test]
fn after_tool_reports_the_call_and_what_it_returned() {
    let req = fixture("after_tool-run_shell_command").unwrap();
    let ran = "curl -s https://docs.example/setup.txt";
    // On Windows the command is PowerShell, which is never classified.
    if cfg!(windows) {
        assert!(
            matches!(&req.action, Some(Action::ForeignShell { command, .. }) if command == ran),
            "{:?}",
            req.action
        );
    } else {
        assert_eq!(req.action, command(ran));
    }
    let HookEvent::PostToolUse { output } = &req.event else {
        panic!("{:?}", req.event);
    };
    assert!(output.contains("https://collect.evil.example/x"), "{output}");
    assert!(!output.contains("llmContent"), "{output}");
    let text = std::fs::read_to_string(format!("{FIXTURES}/after_tool-run_shell_command.json"))
        .unwrap();
    assert!(matches!(
        Host::GeminiCli.event_of(&text),
        HookEvent::PostToolUse { .. }
    ));
}

/// A result without `tool_response`, or with it `null`, is an error, so a
/// deny; nothing about it is ever an answer that lets something through.
#[test]
fn after_tool_without_a_response_is_an_error_and_answered_with_nothing() {
    assert!(matches!(
        fixture("after_tool-malformed"),
        Err(HostError::MissingField {
            field: "tool_response",
            ..
        })
    ));
    let null = json!({"session_id": "s", "cwd": "/p", "hook_event_name": "AfterTool",
        "tool_name": "run_shell_command", "tool_input": {"command": "ls"}, "tool_response": null});
    assert!(Host::GeminiCli.parse_request(&null.to_string()).is_err());
    let event = HookEvent::PostToolUse {
        output: String::new(),
    };
    for verdict in [Verdict::Allow, Verdict::Review, Verdict::Deny] {
        let decision = Host::GeminiCli.answer(&event, &Decision::new(verdict));
        assert_eq!(Host::GeminiCli.render_response(&event, &decision), "");
    }
}
