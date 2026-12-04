//! `openmoat serve` (ADR-066, ADR-157) over a real loopback socket: the
//! console's page without a token, the API only with it, the `Host` and
//! `Origin` checks, metadata only unless `--full-text`, read-only, and the
//! refusals before it listens. An agent among its parents is refused in
//! `human_only.rs`.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, ChildStdout, Stdio};

use serde_json::Value;

use crate::common::{OK, Sandbox, USAGE, stderr};
use crate::hosts::dir_of;
use openmoat_hosts::Host;

/// A running `openmoat serve`, killed on drop.
struct Running {
    child: Child,
    _stdout: BufReader<ChildStdout>,
    addr: SocketAddr,
    token: String,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Start `openmoat serve` as a person would and read the link it prints.
fn start(sb: &Sandbox, extra: &[&str]) -> Running {
    let mut child = sb
        .command()
        .args(["serve", "--no-open"])
        .args(extra)
        .env("MOAT_ASSUME_TTY", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut link = None;
    for _ in 0..6 {
        let mut printed = String::new();
        if stdout.read_line(&mut printed).unwrap() == 0 {
            break;
        }
        if let Some(rest) = printed.trim().strip_prefix("http://") {
            link = Some(rest.to_owned());
            break;
        }
    }
    let link = link.expect("openmoat serve printed no link");
    let (addr, token) = link.split_once("/#token=").unwrap();
    Running {
        child,
        _stdout: stdout,
        addr: addr.parse().unwrap(),
        token: token.to_owned(),
    }
}

impl Running {
    /// The raw response to `head`.
    fn raw(&self, head: &str) -> String {
        let mut stream = TcpStream::connect(self.addr).unwrap();
        stream.write_all(head.as_bytes()).unwrap();
        let mut out = String::new();
        stream.read_to_string(&mut out).unwrap();
        out
    }

    /// `GET target` with the right `Host` and `headers`.
    fn get(&self, target: &str, headers: &str) -> String {
        self.raw(&format!(
            "GET {target} HTTP/1.1\r\nHost: {}\r\n{headers}\r\n",
            self.addr
        ))
    }

    fn bearer(&self) -> String {
        format!("Authorization: Bearer {}\r\n", self.token)
    }

    /// The JSON body of `GET /api/v1/<path>` with the token.
    fn api(&self, path: &str) -> Value {
        let response = self.get(&format!("/api/v1/{path}"), &self.bearer());
        assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
        let (_, body) = response.split_once("\r\n\r\n").unwrap();
        serde_json::from_str(body).unwrap()
    }
}

#[test]
fn serve_answers_the_api_only_with_the_token_and_shows_metadata_only() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    sb.guard_bash("serve-1", &sb.project(), "cat ~/.ssh/id_rsa");
    sb.guard_bash("serve-1", &sb.project(), "ls");
    let server = start(&sb, &[]);
    assert_eq!(server.token.len(), 64);

    // Without the token, or with another, the API says nothing.
    for target in [
        "/api/v1/decisions",
        "/api/v1/inbox",
        "/api/v1/nope",
        "/api/",
    ] {
        let response = server.get(target, "");
        assert!(
            response.starts_with("HTTP/1.1 401 "),
            "{target}: {response}"
        );
        assert!(!response.contains("id_rsa"), "{response}");
    }
    let wrong = format!("Authorization: Bearer {}\r\n", "0".repeat(64));
    assert!(
        server
            .get("/api/v1/decisions", &wrong)
            .starts_with("HTTP/1.1 401 ")
    );
    // Nor in the address, where history and logs would keep it.
    let in_address = server.get(
        &format!("/api/v1/inbox?token={}", server.token),
        &server.bearer(),
    );
    assert!(in_address.starts_with("HTTP/1.1 400 "), "{in_address}");

    // DNS rebinding and another site's page: refused, token or not.
    let rebound = server.raw(&format!(
        "GET /api/v1/decisions HTTP/1.1\r\nHost: evil.example:{}\r\n{}\r\n",
        server.addr.port(),
        server.bearer()
    ));
    assert!(rebound.starts_with("HTTP/1.1 403 "), "{rebound}");
    let cross = server.get(
        "/api/v1/decisions",
        &format!("Origin: http://evil.example\r\n{}", server.bearer()),
    );
    assert!(cross.starts_with("HTTP/1.1 403 "), "{cross}");

    // Read-only: no other method.
    let post = server.raw(&format!(
        "POST /api/v1/approvals HTTP/1.1\r\nHost: {}\r\n{}Content-Length: 0\r\n\r\n",
        server.addr,
        server.bearer()
    ));
    assert!(post.starts_with("HTTP/1.1 405 "), "{post}");

    // The decisions are there, metadata only: hashes, never the command.
    let decisions = server.api("decisions");
    let items = decisions["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{decisions}");
    assert_eq!(items[1]["verdict"], "deny");
    assert_eq!(items[1]["call"]["shown"], "hash");
    assert!(!decisions.to_string().contains("id_rsa"), "{decisions}");
    let sessions = server.api("sessions?range=24h");
    assert_eq!(sessions["items"][0]["calls"], 2, "{sessions}");
    let inbox = server.api("inbox");
    assert_eq!(inbox["workspace"], "personal");
    let machine = server.api("machines/local");
    assert_eq!(machine["machine"]["fullText"], false);

    // The page: no token needed, strict headers, no cookie, no CORS.
    let page = server.get("/", "");
    assert!(page.starts_with("HTTP/1.1 200 "), "{page}");
    assert!(
        page.contains("Content-Security-Policy: default-src 'none'; script-src 'self'"),
        "{page}"
    );
    assert!(page.contains("Referrer-Policy: no-referrer"), "{page}");
    let lower = page.to_ascii_lowercase();
    assert!(!lower.contains("set-cookie") && !lower.contains("access-control-"));
    assert!(!page.contains("id_rsa"), "{page}");
}

#[test]
fn serve_full_text_shows_the_masked_calls() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    sb.guard_bash("serve-2", &sb.project(), "cat ~/.ssh/id_rsa");
    let server = start(&sb, &["--full-text"]);
    let decisions = server.api("decisions");
    assert_eq!(
        decisions["items"][0]["call"]["shown"], "text",
        "{decisions}"
    );
    assert!(decisions.to_string().contains("id_rsa"), "{decisions}");
}

#[test]
fn serve_refuses_any_address_but_loopback_and_a_missing_terminal() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    for listen in ["0.0.0.0:0", "[::]:0", "127.0.0.2:0"] {
        let mut cmd = sb.command();
        cmd.args(["serve", "--no-open", "--listen", listen])
            .env("MOAT_ASSUME_TTY", "1");
        let out = crate::common::output(&mut cmd, None);
        assert_eq!(out.status.code(), Some(USAGE), "{listen}");
        assert!(
            stderr(&out).contains("127.0.0.1 or [::1] only"),
            "{}",
            stderr(&out)
        );
    }
    // No terminal: a hook or a script.
    let out = sb.moat(&["serve"]);
    assert_ne!(out.status.code(), Some(OK));
    assert!(
        stderr(&out).contains("must be run by a person"),
        "{}",
        stderr(&out)
    );
}
