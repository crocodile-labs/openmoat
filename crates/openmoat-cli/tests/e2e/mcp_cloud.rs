//! `openmoat cloud mcp connect` and `status` (ADR-170) through the real
//! binary, in a throwaway home: the entry each agent gets, its backup, its
//! pin and its removal by `uninstall`; a second run that changes nothing; an
//! `openmoat` entry of the person's own left alone; YAML left to the person;
//! and which address is used: `OPENMOAT_CLOUD_MCP`, the address the enrolled
//! Cloud names (a fake Cloud on loopback, like `cloud.rs`'s), and an error,
//! with nothing written, for a Cloud without Hosted MCP or a self-hosted one
//! that cannot be asked. No test connects to an MCP server.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::process::Output;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use serde_json::{Value, json};

use crate::common::{OK, Sandbox, output, text};
use crate::hosts::{dir_of, mcp_user_file};
use openmoat_hosts::Host;

const MCP: &str = "https://mcp.acme.example";

/// A fake Cloud answering `GET /v1/discovery` with `body`; counts the requests.
struct Discovery {
    port: u16,
    asked: Arc<AtomicUsize>,
}

impl Discovery {
    fn start(body: Value) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
                    head.push(byte[0]);
                }
                let found = head.starts_with(b"GET /v1/discovery ");
                count.fetch_add(usize::from(found), Ordering::SeqCst);
                let (status, text) = if found {
                    (200, body.to_string())
                } else {
                    (404, String::new())
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: \
                     {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
            }
        });
        Self { port, asked }
    }

    fn api(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

/// Write the enrolment record `openmoat cloud enrol` keeps, naming `api`.
fn enrolled_with(sb: &Sandbox, api: &str) {
    let dir = sb.home.join(".moat/delivery");
    std::fs::create_dir_all(&dir).unwrap();
    let record = json!({
        "org": "acme-labs", "machine": "m_01hx", "api": api, "name": null,
        "protocol": "1.2", "key_mode": "cloud_held", "enrolled_ms": 1
    });
    std::fs::write(dir.join("cloud.enrolment.json"), record.to_string()).unwrap();
}

/// `openmoat cloud mcp <args>` as a person, with `env` set.
fn cloud_mcp(sb: &Sandbox, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut cmd = sb.command();
    cmd.args(["cloud", "mcp"])
        .args(args)
        .env("MOAT_ASSUME_TTY", "1");
    for (key, value) in env {
        cmd.env(key, value);
    }
    output(&mut cmd, None)
}

fn read(sb: &Sandbox, host: Host) -> Value {
    serde_json::from_str(&std::fs::read_to_string(mcp_user_file(sb, host)).unwrap()).unwrap()
}

fn tool_call(sb: &Sandbox) -> Output {
    let payload = json!({
        "session_id": "s1", "cwd": sb.home.to_string_lossy(), "hook_event_name": "PreToolUse",
        "tool_name": "mcp__openmoat__search_sessions", "tool_input": {}, "tool_use_id": "t1"
    });
    sb.guard(Host::ClaudeCode.id(), &payload.to_string())
}

#[test]
fn connect_adds_the_entry_backed_up_and_pinned_and_uninstall_takes_it_out() {
    let sb = Sandbox::bare(&[&dir_of(Host::ClaudeCode)]);
    let file = mcp_user_file(&sb, Host::ClaudeCode);
    std::fs::write(&file, json!({"numStartups": 3}).to_string()).unwrap();
    let init = sb.moat(&["init", "--yes"]);
    assert_eq!(init.status.code(), Some(OK), "{}", text(&init));

    let env = [("OPENMOAT_CLOUD_MCP", MCP)];
    let out = cloud_mcp(&sb, &["connect"], &env);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("(OPENMOAT_CLOUD_MCP)"),
        "{}",
        text(&out)
    );
    assert!(text(&out).contains("added `openmoat`"), "{}", text(&out));
    let now = read(&sb, Host::ClaudeCode);
    assert_eq!(
        now["mcpServers"]["openmoat"],
        json!({"url": MCP, "type": "http"})
    );
    assert_eq!(now["numStartups"], 3, "the rest of the file stays");
    let backup = std::fs::read_to_string(format!("{}.moat-mcp-backup", file.display())).unwrap();
    assert!(!backup.contains("openmoat"), "{backup}");
    let call = tool_call(&sb);
    assert_eq!(
        call.status.code(),
        Some(OK),
        "connect pins what it wrote: {}",
        text(&call)
    );

    let bytes = std::fs::read(&file).unwrap();
    let again = cloud_mcp(&sb, &["connect"], &env);
    assert_eq!(again.status.code(), Some(OK), "{}", text(&again));
    assert!(
        text(&again).contains("already connected"),
        "{}",
        text(&again)
    );
    assert_eq!(
        std::fs::read(&file).unwrap(),
        bytes,
        "nothing written the second time"
    );

    let status = cloud_mcp(&sb, &["status"], &env);
    assert!(text(&status).contains("connected ("), "{}", text(&status));

    let gone = sb.moat_as_person(&["uninstall"]);
    assert!(
        text(&gone).contains("Hosted MCP entry removed"),
        "{}",
        text(&gone)
    );
    assert!(
        read(&sb, Host::ClaudeCode)["mcpServers"]
            .get("openmoat")
            .is_none()
    );
}

#[test]
fn an_openmoat_entry_of_the_persons_own_is_refused_and_left_alone() {
    let sb = Sandbox::bare(&[&dir_of(Host::ClaudeCode)]);
    let file = mcp_user_file(&sb, Host::ClaudeCode);
    let own =
        json!({"mcpServers": {"openmoat": {"command": "openmoat", "args": ["mcp", "serve"]}}});
    std::fs::write(&file, own.to_string()).unwrap();
    let out = cloud_mcp(&sb, &["connect"], &[("OPENMOAT_CLOUD_MCP", MCP)]);
    assert_ne!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("already has an MCP server named `openmoat`"),
        "{}",
        text(&out)
    );
    assert_eq!(read(&sb, Host::ClaudeCode), own);
    let status = cloud_mcp(&sb, &["status"], &[("OPENMOAT_CLOUD_MCP", MCP)]);
    assert!(text(&status).contains("not set up"), "{}", text(&status));
}

#[test]
fn a_yaml_agent_gets_the_lines_to_add_and_nothing_is_written() {
    let sb = Sandbox::bare(&[&dir_of(Host::Hermes)]);
    let file = mcp_user_file(&sb, Host::Hermes);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "model: x\n").unwrap();
    let out = cloud_mcp(
        &sb,
        &["connect", Host::Hermes.id()],
        &[("OPENMOAT_CLOUD_MCP", MCP)],
    );
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("  mcp_servers:\n    openmoat:\n      url: https://mcp.acme.example"),
        "{}",
        text(&out)
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "model: x\n");
}

#[test]
fn the_enrolled_cloud_names_the_address_and_status_follows_it() {
    let sb = Sandbox::bare(&[&dir_of(Host::ClaudeCode)]);
    let cloud = Discovery::start(json!({"version": 1, "mcp": MCP}));
    enrolled_with(&sb, &cloud.api());
    let before = cloud_mcp(&sb, &["status"], &[]);
    assert_eq!(before.status.code(), Some(OK), "{}", text(&before));
    assert!(text(&before).contains("(your Cloud)"), "{}", text(&before));
    assert!(text(&before).contains("not set up"), "{}", text(&before));
    let out = cloud_mcp(&sb, &["connect"], &[]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(
        read(&sb, Host::ClaudeCode)["mcpServers"]["openmoat"]["url"],
        MCP
    );
    assert!(text(&cloud_mcp(&sb, &["status"], &[])).contains("connected ("));
    assert!(cloud.asked.load(Ordering::SeqCst) >= 3);
}

#[test]
fn a_cloud_without_hosted_mcp_or_out_of_reach_self_hosted_is_an_error_and_nothing_is_written() {
    let sb = Sandbox::bare(&[&dir_of(Host::ClaudeCode)]);
    let file = mcp_user_file(&sb, Host::ClaudeCode);
    let cloud = Discovery::start(json!({"version": 1, "mcp": null}));
    enrolled_with(&sb, &cloud.api());
    let out = cloud_mcp(&sb, &["connect"], &[]);
    assert_ne!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("runs no Hosted MCP server"),
        "{}",
        text(&out)
    );
    assert!(text(&out).contains("OPENMOAT_CLOUD_MCP"), "{}", text(&out));
    assert!(!file.exists(), "nothing written");

    // A self-hosted Cloud that does not answer: its address is never guessed.
    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    enrolled_with(&sb, &format!("http://127.0.0.1:{closed}"));
    let out = cloud_mcp(&sb, &["connect"], &[]);
    assert_ne!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("cannot ask the Cloud"),
        "{}",
        text(&out)
    );
    assert!(text(&out).contains("OPENMOAT_CLOUD_MCP"), "{}", text(&out));
    assert!(!file.exists(), "nothing written");
    assert!(!text(&out).contains("mcp.openmoat.dev"), "{}", text(&out));

    // The person's own address still works.
    let named = cloud_mcp(&sb, &["connect"], &[("OPENMOAT_CLOUD_MCP", MCP)]);
    assert_eq!(named.status.code(), Some(OK), "{}", text(&named));
    let refused = cloud_mcp(
        &sb,
        &["status"],
        &[("OPENMOAT_CLOUD_MCP", "http://mcp.acme.example")],
    );
    assert_ne!(
        refused.status.code(),
        Some(OK),
        "https only: {}",
        text(&refused)
    );
}

#[test]
fn status_cannot_tell_from_a_file_it_cannot_read() {
    let sb = Sandbox::bare(&[&dir_of(Host::ClaudeCode)]);
    std::fs::write(mcp_user_file(&sb, Host::ClaudeCode), "{").unwrap();
    let out = cloud_mcp(&sb, &["status"], &[("OPENMOAT_CLOUD_MCP", MCP)]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(text(&out).contains("can't tell"), "{}", text(&out));
    let connect = cloud_mcp(&sb, &["connect"], &[("OPENMOAT_CLOUD_MCP", MCP)]);
    assert_ne!(connect.status.code(), Some(OK), "{}", text(&connect));
    assert_eq!(
        std::fs::read_to_string(mcp_user_file(&sb, Host::ClaudeCode)).unwrap(),
        "{"
    );
}
