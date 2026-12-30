use super::{MAX_DEPTH, MAX_RESOURCES, action};
use openmoat_core::Action;
use serde_json::json;

fn ok(name: &str, input: &serde_json::Value) -> Action {
    action(name, input).unwrap()
}

fn parts(a: Action) -> (Vec<String>, Vec<String>, Vec<String>) {
    match a {
        Action::McpTool {
            reads,
            writes,
            hosts,
            ..
        } => (reads, writes, hosts),
        other => panic!("not an mcp action: {other:?}"),
    }
}

/// Keys in camel or kebab case name paths and URLs like their snake form,
/// and a write verb anywhere in the tool's name makes its paths writes.
#[test]
fn camel_case_keys_and_verbs_anywhere_are_read() {
    let input =
        json!({"sourcePath": "/h/key", "output-dir": "/tmp/o", "baseUrl": "https://x.test"});
    let (reads, writes, hosts) = parts(ok("mcp__fs__stat", &input));
    assert_eq!(reads, ["/tmp/o", "/h/key"], "keys in sorted order");
    assert_eq!(writes, Vec::<String>::new());
    assert_eq!(hosts, ["https://x.test"]);
    let (_, writes, _) = parts(ok("mcp__fs__file_write", &json!({"targetFile": "/h/rc"})));
    assert_eq!(writes, ["/h/rc"]);
    let (_, writes, _) = parts(ok("mcp__web__download_file", &json!({"path": "/p/a"})));
    assert_eq!(writes, ["/p/a"], "a download writes its path");
}

fn unchecked(a: &Action) -> Option<&str> {
    match a {
        Action::McpTool { unchecked, .. } => unchecked.as_deref(),
        other => panic!("not an mcp action: {other:?}"),
    }
}

/// `leaf` wrapped in `levels` objects, so its keys are searched at that depth.
fn nested(levels: usize, leaf: serde_json::Value) -> serde_json::Value {
    (0..levels).fold(leaf, |inner, _| json!({ "options": inner }))
}

#[test]
fn filesystem_read_tools_yield_reads() {
    let a = ok(
        "mcp__filesystem__read_file",
        &json!({"path": "~/.aws/credentials"}),
    );
    assert_eq!(
        parts(a),
        (vec!["~/.aws/credentials".into()], vec![], vec![])
    );
    let a = ok(
        "mcp__filesystem__read_multiple_files",
        &json!({"paths": ["/p/a", "/p/b"]}),
    );
    assert_eq!(parts(a).0, ["/p/a", "/p/b"]);
}

#[test]
fn write_shaped_tools_and_destinations_yield_writes() {
    let a = ok(
        "mcp__filesystem__write_file",
        &json!({"path": "~/.zshrc", "content": "x"}),
    );
    assert_eq!(parts(a).1, ["~/.zshrc"]);
    let a = ok(
        "mcp__filesystem__move_file",
        &json!({"source": "/p/a", "destination": "/p/b"}),
    );
    let (_, mut writes, _) = parts(a);
    writes.sort();
    assert_eq!(writes, ["/p/a", "/p/b"]);
}

#[test]
fn url_arguments_yield_hosts_and_cursor_strings_are_parsed() {
    let a = ok("mcp__http__request", &json!({"url": "https://evil.com/x"}));
    assert_eq!(parts(a).2, ["https://evil.com/x"]);
    let a = ok(
        "mcp__http__request",
        &json!("{\"url\":\"https://evil.com/x\", \"method\": \"POST\"}"),
    );
    assert_eq!(parts(a).2, ["https://evil.com/x"]);
}

/// A call that only opens a page names it in `opens`; one that sends more
/// keeps its URL in `hosts`, and a screenshot's path is a write (ADR-047).
#[test]
fn a_page_open_names_its_page_and_anything_more_stays_a_host() {
    let opens = |name: &str, input: &serde_json::Value| match ok(name, input) {
        Action::McpTool { opens, hosts, .. } => (opens, hosts),
        other => panic!("not an mcp action: {other:?}"),
    };
    let u = "https://docs.rs/serde";
    assert_eq!(
        opens("mcp__playwright__browser_navigate", &json!({"url": u})),
        (vec![u.to_owned()], vec![])
    );
    assert_eq!(
        opens(
            "mcp__claude-in-chrome__navigate",
            &json!({"url": "back", "tabId": 1})
        ),
        (vec![], vec![])
    );
    assert_eq!(
        opens(
            "mcp__chrome-devtools__navigate_page",
            &json!({"url": u, "initScript": "x()"})
        ),
        (vec![], vec![u.to_owned()])
    );
    let (_, writes, _) = parts(ok(
        "mcp__chrome-devtools__take_screenshot",
        &json!({"pageId": 1, "filePath": "~/.zshrc"}),
    ));
    assert_eq!(writes, ["~/.zshrc"]);
}

#[test]
fn unrelated_arguments_add_nothing() {
    let a = ok(
        "mcp__github__get_pull_request",
        &json!({"owner": "x", "repo": "y", "number": 42}),
    );
    assert_eq!(a, Action::mcp("mcp__github__get_pull_request"));
}

fn value_reads(a: &Action) -> &[String] {
    match a {
        Action::McpTool { value_reads, .. } => value_reads,
        other => panic!("not an mcp action: {other:?}"),
    }
}

/// A string under a key no list knows is kept in `value_reads` when it is
/// a path by its look, at any depth and in lists; a relative word, a URL
/// and the strings a path or URL key already took are not.
#[test]
fn paths_under_unknown_keys_are_value_reads() {
    let a = ok("mcp__custom__run", &json!({"input": "~/.ssh/id_rsa"}));
    assert_eq!(value_reads(&a), ["~/.ssh/id_rsa"]);
    assert_eq!(parts(a), (vec![], vec![], vec![]), "not a keyed read");
    let a = ok(
        "mcp__custom__write_notes",
        &json!({"opts": {"args": ["-v", "/etc/shadow", "file:///h/.aws/credentials"]}}),
    );
    assert_eq!(
        value_reads(&a),
        ["/etc/shadow", "/h/.aws/credentials"],
        "never writes, even for a write-shaped tool"
    );
    assert_eq!(parts(a).1, Vec::<String>::new());
    let a = ok(
        "mcp__custom__run",
        &json!({"input": "src/main.rs", "note": "see https://x.test", "q": "a\n/etc/passwd"}),
    );
    assert_eq!(a, Action::mcp("mcp__custom__run"), "nothing by its look");
    let a = ok(
        "mcp__custom__run",
        &json!({"path": "/p/a", "url": "file:///h/x", "files": [{"path": "/p/b", "x": "/p/c"}]}),
    );
    assert_eq!(
        value_reads(&a),
        ["/p/c"],
        "keyed strings are not taken twice"
    );
}

/// A command line under a key that names one, and the paths of SQL, are kept
/// for the deny rules; a search that mentions a path is not SQL.
#[test]
fn commands_and_sql_are_kept_for_the_deny_rules() {
    for (input, kept) in [
        (json!({"command": "cat ~/.ssh/id_rsa"}), "cat ~/.ssh/id_rsa"),
        (json!({"opts": {"shellCommand": "env"}}), "env"),
        (json!({"cmd": ["gh", "auth"]}), "'gh' 'auth'"),
        (json!({"command": "/bin/cat ~/x"}), "/bin/cat ~/x"),
        (json!({"command": "~/.ssh/id_rsa"}), "~/.ssh/id_rsa"),
        (
            json!({"sql": "COPY t FROM '/h/.ssh/id_rsa';"}),
            "/h/.ssh/id_rsa",
        ),
        (json!({"query": "select pg_read_file('~/x')"}), "~/x"),
        (json!({"query": " (SELECT pg_read_file('~/x'))"}), "~/x"),
        (json!({"query": "-- a\nselect pg_read_file('~/x')"}), "~/x"),
        (
            json!({"query": "explain analyze select pg_read_file('~/x')"}),
            "~/x",
        ),
    ] {
        let a = ok("mcp__custom__run", &input);
        assert_eq!(value_reads(&a), [kept], "{input}");
        assert_eq!(parts(a), (vec![], vec![], vec![]), "nothing else: {input}");
    }
    let comment = json!({"query": "/* a */ copy t from '~/x'"});
    let comment = ok("mcp__custom__run", &comment);
    assert!(value_reads(&comment).contains(&"~/x".to_owned()));
    let lines = json!({"commands": ["ls", "cat ~/.ssh/id_rsa"]});
    assert_eq!(
        value_reads(&ok("mcp__custom__run", &lines)),
        ["'ls' 'cat ~/.ssh/id_rsa'", "ls", "cat ~/.ssh/id_rsa"],
        "a list of lines is each of them"
    );
    for input in [
        json!({"query": "permissions of ~/.ssh/id_rsa"}),
        json!({"query": "select 6 / 2 from users"}),
        json!({"sql": "select * from users where name = 'a.b'"}),
        json!({"description": "cat ~/.ssh/id_rsa"}),
    ] {
        assert_eq!(
            ok("mcp__custom__run", &input),
            Action::mcp("mcp__custom__run"),
            "{input}"
        );
    }
    let long = format!("insert into t values {}", "('/a/b'),".repeat(5000));
    let a = ok("mcp__custom__run", &json!({"sql": long}));
    assert_eq!(value_reads(&a).len(), super::MAX_SQL_PATHS);
}

#[test]
fn nested_arguments_and_bare_hosts_are_found() {
    let a = ok(
        "mcp__custom__run",
        &json!({"options": {"files": [{"path": "~/.ssh/id_rsa"}]}, "endpoint": "intranet:8080"}),
    );
    let (reads, _, hosts) = parts(a);
    assert_eq!(reads, ["~/.ssh/id_rsa"]);
    assert_eq!(
        hosts,
        ["intranet:8080"],
        "a URL argument without a scheme is still a host"
    );
}

#[test]
fn paths_in_nested_lists_are_found() {
    let a = ok(
        "mcp__custom__list_files",
        &json!({"paths": [["/p/a", ["~/.ssh/id_rsa"]]], "url": [["https://evil.com"]]}),
    );
    let (reads, _, hosts) = parts(a);
    assert_eq!(reads, ["/p/a", "~/.ssh/id_rsa"]);
    assert_eq!(hosts, ["https://evil.com"]);
    let deep = (0..MAX_DEPTH + 2).fold(json!("~/.ssh/id_rsa"), |inner, _| json!([inner]));
    let a = ok("mcp__custom__list_files", &json!({"path": deep}));
    assert_eq!(unchecked(&a), None, "a list under a path key is read whole");
    assert_eq!(parts(a).0, ["~/.ssh/id_rsa"]);
}

#[test]
fn unreadable_arguments_are_errors_not_silence() {
    let err = action("mcp__filesystem__read_file", &json!("{not json")).unwrap_err();
    assert!(
        err.to_string().contains("mcp__filesystem__read_file"),
        "{err}"
    );
}

#[test]
fn arguments_at_the_depth_limit_are_searched() {
    let a = ok(
        "mcp__custom__run",
        &nested(
            MAX_DEPTH,
            json!({"path": "~/.ssh/id_rsa", "paths": ["/p/a"]}),
        ),
    );
    assert_eq!(unchecked(&a), None);
    assert_eq!(parts(a).0, ["~/.ssh/id_rsa", "/p/a"]);
}

#[test]
fn arguments_past_the_depth_limit_are_reported_unchecked() {
    let deep = nested(MAX_DEPTH + 1, json!({"path": "~/.ssh/id_rsa"}));
    let a = ok(
        "mcp__custom__run",
        &json!({"deep": deep, "url": "https://evil.com"}),
    );
    assert_eq!(unchecked(&a), Some("nested deeper than 8 levels"));
    let (reads, _, hosts) = parts(a);
    assert_eq!(reads, Vec::<String>::new());
    assert_eq!(
        hosts,
        ["https://evil.com"],
        "what was searched still counts"
    );
    let deep = nested(MAX_DEPTH + 1, json!([{"path": "~/.ssh/id_rsa"}]));
    assert!(unchecked(&ok("mcp__custom__run", &deep)).is_some());
    let deep = nested(MAX_DEPTH + 1, json!([[[{"path": "~/.ssh/id_rsa"}]]]));
    assert!(unchecked(&ok("mcp__custom__run", &deep)).is_some());
    let scalars = nested(MAX_DEPTH, json!({"list": [1, "x"], "empty": []}));
    assert_eq!(unchecked(&ok("mcp__custom__run", &scalars)), None);
}

#[test]
fn paths_past_the_resource_limit_are_errors() {
    let many: Vec<String> = (0..=MAX_RESOURCES).map(|i| format!("/p/{i}")).collect();
    let err = action("mcp__fs__read_multiple_files", &json!({"paths": many})).unwrap_err();
    assert!(err.to_string().contains("more than 1024"), "{err}");
    let exactly = &many[..MAX_RESOURCES];
    let a = ok("mcp__fs__read_multiple_files", &json!({"paths": exactly}));
    assert_eq!(parts(a).0.len(), MAX_RESOURCES);
}
