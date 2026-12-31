//! `openmoat cloud enrol`, `status` and `leave`, and the Cloud sink (ADR-152,
//! ADR-153), against a fake OpenMoat Cloud on loopback: the device flow's
//! every ending, what is kept and where, what the sink sends once a person
//! accepted it, and leaving. Like the delivery tests, these need a sandbox
//! that lets them bind a port. `cloud/pair.rs` has the onboarding page's way
//! (`--pair`, ADR-163); `cloud/analytics.rs` the analytics groups (ADR-169);
//! `cloud/inventory.rs` the inventory snapshot (ADR-172).

mod analytics;
mod inventory;
mod pair;

use std::collections::VecDeque;
use std::io::Write as _;
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::common::{OK, Sandbox, bash_payload, output, stdout, text};
use crate::hosts::dir_of;
use openmoat_hosts::Host;
use openmoat_protocol::CURRENT;

/// A made-up machine token, built at run time.
fn machine_token() -> String {
    ["mt", &"Zq9".repeat(14)].join("_")
}

/// A made-up organisation key.
fn org_key() -> String {
    "4b".repeat(32)
}

/// One request the fake received.
#[derive(Debug, Clone)]
struct Got {
    path: String,
    authorization: Option<String>,
    body: Value,
}

/// A fake Cloud: answers the device flow from `polls`, accepts leave and
/// decision batches, answers its discovery document, and keeps every
/// request. It reads `speaks`, this build's protocol unless a test says
/// otherwise ([`FakeCloud::speak`]).
struct FakeCloud {
    port: u16,
    got: Arc<Mutex<Vec<Got>>>,
    speaks: Arc<Mutex<String>>,
}

impl FakeCloud {
    fn start(polls: Vec<Value>) -> Self {
        Self::serve(polls, None)
    }

    /// A Cloud that refuses every sign-in's start with `status`, as one refuses
    /// a pairing code that is unknown, used or expired.
    fn refusing_start(status: u16) -> Self {
        Self::serve(Vec::new(), Some(status))
    }

    fn serve(polls: Vec<Value>, start_refusal: Option<u16>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let got = Arc::new(Mutex::new(Vec::new()));
        let kept = got.clone();
        let polls = Arc::new(Mutex::new(VecDeque::from(polls)));
        let speaks = Arc::new(Mutex::new(CURRENT.to_string()));
        let reads = speaks.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                stream
                    .set_read_timeout(Some(Duration::from_secs(20)))
                    .unwrap();
                let Some((head, body)) = read(&mut stream) else {
                    continue;
                };
                let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
                let authorization = head.lines().find_map(|l| {
                    l.strip_prefix("Authorization: ")
                        .map(|v| v.trim().to_owned())
                });
                let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                kept.lock().unwrap().push(Got {
                    path: path.clone(),
                    authorization,
                    body,
                });
                // The version the fake reads: this build's unless a test
                // says otherwise, so the sink sends every group.
                let v = reads.lock().unwrap().clone();
                let answer = match path.as_str() {
                    "/v1/discovery" => json!({ "version": 1, "mcp": null, "protocol": v }),
                    "/v1/enrol/start" => json!({
                        "v": v, "device_code": "d".repeat(24), "user_code": "KQ7M-4TXD",
                        "verification_uri": "https://app.openmoat.example/device",
                        "expires_in": 30, "interval": 1
                    }),
                    "/v1/enrol/poll" => {
                        let status = polls
                            .lock()
                            .unwrap()
                            .pop_front()
                            .unwrap_or(json!("expired"));
                        json!({ "v": v, "status": status })
                    }
                    _ => json!({}),
                };
                let status = match start_refusal {
                    Some(refused) if path == "/v1/enrol/start" => refused,
                    _ => 200,
                };
                let text = answer.to_string();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: \
                     {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
            }
        });
        Self { port, got, speaks }
    }

    /// From now on the fake reads `version` (`"1.2"`): its enrolment answers
    /// carry it, and its discovery document names it.
    fn speak(&self, version: &str) {
        version.clone_into(&mut self.speaks.lock().unwrap());
    }

    fn api(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    fn got(&self, path: &str) -> Vec<Got> {
        self.got
            .lock()
            .unwrap()
            .iter()
            .filter(|g| g.path == path)
            .cloned()
            .collect()
    }
}

fn read(stream: &mut impl std::io::Read) -> Option<(String, Vec<u8>)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let end = loop {
        if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    let length: usize = head
        .lines()
        .find_map(|l| l.strip_prefix("Content-Length: "))
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    while buf.len() < end + length {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Some((head, buf[end..].to_vec()))
}

/// A `cloud_held` answer, as a Personal or Teams Cloud sends it (ADR-156).
fn enrolled() -> Value {
    enrolled_as(&json!({ "key_mode": "cloud_held", "org_key": org_key() }))
}

/// An enrolment answer with the key fields `key`.
fn enrolled_as(key: &Value) -> Value {
    let mut body = json!({
        "org": "acme-labs", "machine": "m_01hx", "token": machine_token(),
        "api": "https://api.openmoat.example",
        "account_email": "maya@acme.example", "org_name": "Acme Labs"
    });
    for (k, v) in key.as_object().into_iter().flatten() {
        body[k] = v.clone();
    }
    json!({ "enrolled": body })
}

/// `cloud enrol acme-labs` as a person, with `extra` arguments, answering
/// `answer`; system files are read under the sandbox's `system/`.
fn enrol_with(
    sb: &Sandbox,
    cloud: &FakeCloud,
    extra: &[&str],
    answer: &str,
) -> std::process::Output {
    let api = cloud.api();
    let mut cmd = sb.command();
    cmd.args(["cloud", "enrol", "acme-labs", "--no-browser", "--api", &api])
        .args(extra)
        .env("MOAT_ASSUME_TTY", "1")
        .env("MOAT_TEST_SYSTEM_ROOT", sb.home.join("system"));
    output(&mut cmd, Some(answer))
}

/// `cloud enrol acme-labs` as a person, answering `answer`: for an individual
/// nothing more is asked or given.
fn enrol(sb: &Sandbox, cloud: &FakeCloud, answer: &str) -> std::process::Output {
    enrol_with(sb, cloud, &[], answer)
}

fn delivery(sb: &Sandbox) -> std::path::PathBuf {
    sb.home.join(".moat/delivery")
}

fn status(sb: &Sandbox) -> Value {
    let out = sb.moat(&["cloud", "status", "--format", "json"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    serde_json::from_str(&stdout(&out)).unwrap()
}

/// The three screens, and neither the token nor the key in them.
fn check_screens(out: &std::process::Output) {
    let shown = text(out);
    assert_eq!(out.status.code(), Some(OK), "{shown}");
    for line in [
        "Your code   KQ7M-4TXD",
        "Check that the browser shows the same code",
        "What Cloud receives",
        "Metadata only (default)",
        "Full text: off",
        "Agents on this machine",
        "Other protocol extras: off",
        "Share analytics? [y/N] ",
        "✓ Signed in as maya@acme.example · organisation Acme Labs",
        "(held by OpenMoat Cloud, encrypted, never used)",
        "is enrolled in Acme Labs",
        "Sends           metadata only · full text off",
        "Approvals       answered on this machine, as before",
        "Stop any time   openmoat cloud leave",
        "Run `openmoat doctor --accept` to start sending.",
        "Until you do, agents' calls are blocked: delivery.yaml changed, and OpenMoat holds \
         every call until a person accepts it.",
    ] {
        assert!(shown.contains(line), "missing `{line}`: {shown}");
    }
    assert!(!shown.contains(&machine_token()), "the token is shown");
    assert!(!shown.contains(&org_key()), "the key is shown");
}

/// What enrol kept: owner-only under delivery/, which agents cannot read,
/// and a sink with metadata only.
fn check_kept(sb: &Sandbox) {
    for name in ["cloud.token", "cloud-org.key", "cloud.enrolment.json"] {
        let path = delivery(sb).join(name);
        assert!(path.is_file(), "{}", path.display());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "{name} is readable by others: {mode:o}");
        }
    }
    let yaml = std::fs::read_to_string(sb.home.join(".moat/delivery.yaml")).unwrap();
    assert!(
        yaml.contains("share: []") && yaml.contains("full_text: false"),
        "{yaml}"
    );
}

/// Nothing is sent before a person accepts the sink; `doctor --accept` names
/// what it sends, and each group a later change turns on or off.
fn accept(sb: &Sandbox) {
    let before = status(sb);
    assert_eq!(before["enrolled"], true);
    assert_eq!(before["sink"]["accepted"], false, "{before}");
    assert_eq!(before["sink"]["share"], json!([]));
    let out = sb.moat_approving(&["doctor", "--accept"]);
    assert!(text(&out).contains("re-pinned"), "{}", text(&out));
    assert!(
        text(&out).contains("Cloud delivery: metadata only · full text off →"),
        "doctor --accept names what the sink sends: {}",
        text(&out)
    );
    assert_eq!(status(sb)["sink"]["accepted"], true);
    let path = sb.home.join(".moat/delivery.yaml");
    let yaml = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, yaml.replace("share: []", "share: [sessions]")).unwrap();
    let out = sb.moat_approving(&["doctor", "--accept"]);
    assert!(
        text(&out).contains("  + sessions: when each session started and ended"),
        "{}",
        text(&out)
    );
    std::fs::write(&path, &yaml).unwrap();
    let out = sb.moat_approving(&["doctor", "--accept"]);
    assert!(text(&out).contains("  - sessions:"), "{}", text(&out));
}

/// A batch with at least one event, once one arrives (the guard's answer
/// starts a run too; whichever sends, the fake has it).
fn first_batch_with_events(cloud: &FakeCloud) -> Option<Got> {
    let with_events = |b: &Got| {
        b.body["events"]["metadata_only"]
            .as_array()
            .is_some_and(|e| !e.is_empty())
    };
    let started = std::time::Instant::now();
    loop {
        let found = cloud.got("/v1/decisions").into_iter().find(with_events);
        if found.is_some() || started.elapsed() > Duration::from_secs(20) {
            return found;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// `audit deliver flush`, once no other delivery run holds the lock: the
/// guard's answer starts a run of its own, and a flush during it is refused
/// with "another delivery run is going" by design.
fn flush_when_free(sb: &Sandbox) -> std::process::Output {
    let started = std::time::Instant::now();
    loop {
        let out = sb.moat_as_person(&["audit", "deliver", "flush"]);
        let busy = text(&out).contains("another delivery run is going");
        if !busy || started.elapsed() > Duration::from_secs(30) {
            return out;
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// The sink sends metadata only, with the machine token.
fn send(sb: &Sandbox, cloud: &FakeCloud) {
    let project = sb.project();
    let command = "cat /srv/acme/payroll-2026.csv";
    sb.guard(
        Host::ClaudeCode.id(),
        &bash_payload("s-cloud", &project, command),
    );
    let out = flush_when_free(sb);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let batch = first_batch_with_events(cloud)
        .unwrap_or_else(|| panic!("no batch with the call: {}", text(&out)));
    assert_eq!(
        batch.body["events"]["metadata_only"][0]["call"]["agent"],
        Host::ClaudeCode.id()
    );
    let bearer = format!("Bearer {}", machine_token());
    assert_eq!(batch.authorization.as_deref(), Some(bearer.as_str()));
    let raw = batch.body.to_string();
    for needle in [
        "payroll",
        "/srv/acme",
        "s-cloud",
        &machine_token(),
        &org_key(),
    ] {
        assert!(!raw.contains(needle), "the batch carries `{needle}`: {raw}");
    }
}

/// Leaving tells Cloud, takes the sink out and deletes what enrol kept; the
/// lock is intact again.
fn leave(sb: &Sandbox, cloud: &FakeCloud) {
    let out = sb.moat_as_person(&["cloud", "leave"]);
    let shown = text(&out);
    assert_eq!(out.status.code(), Some(OK), "{shown}");
    assert!(
        shown.contains("told: this machine's token is revoked"),
        "{shown}"
    );
    let left = &cloud.got("/v1/machines/leave")[0];
    assert_eq!(left.body["machine"], "m_01hx");
    let bearer = format!("Bearer {}", machine_token());
    assert_eq!(left.authorization.as_deref(), Some(bearer.as_str()));
    assert!(!delivery(sb).join("cloud.token").exists());
    assert!(!delivery(sb).join("cloud-org.key").exists());
    assert!(!sb.home.join(".moat/delivery.yaml").exists());
    assert_eq!(status(sb)["enrolled"], false);
    let out = sb.guard(
        Host::ClaudeCode.id(),
        &bash_payload("s2", &sb.project(), "git status"),
    );
    assert!(!text(&out).contains("kernel-integrity"), "{}", text(&out));
}

/// Enrol, accept, send, leave: the whole path a person takes.
// coverage: ASI09
#[test]
fn enrol_accept_send_and_leave() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![json!("pending"), enrolled()]);
    check_screens(&enrol(&sb, &cloud, "\n"));
    // The start names the organisation, at this build's protocol version.
    let start = &cloud.got("/v1/enrol/start")[0].body;
    assert_eq!(start["org"], "acme-labs");
    assert_eq!(start["v"], CURRENT.to_string());
    check_kept(&sb);
    accept(&sb);
    send(&sb, &cloud);
    sent_status(&sb);
    leave(&sb, &cloud);
}

/// After a send, `cloud status` gives the time and its age, and says the
/// machine keeps protecting whatever happens to a browser session.
fn sent_status(sb: &Sandbox) {
    let out = sb.moat(&["cloud", "status"]);
    let shown = stdout(&out);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(shown.contains("is enrolled in acme-labs"), "{shown}");
    assert!(shown.contains("  Accepted        yes"), "{shown}");
    let last = shown
        .lines()
        .find(|l| l.starts_with("  Last sent       "))
        .unwrap_or_else(|| panic!("no Last sent line: {shown}"));
    assert!(
        last.contains(" UTC · ") && (last.ends_with(" ago") || last.ends_with("just now")),
        "{last}"
    );
    assert!(
        shown.contains("it keeps checking every call and keeps reporting"),
        "{shown}"
    );
}

#[test]
fn a_refused_or_expired_sign_in_changes_nothing() {
    for (polls, says) in [
        (
            vec![json!("pending"), json!("denied")],
            "refused in the browser",
        ),
        (vec![json!("expired")], "expired"),
    ] {
        let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
        let cloud = FakeCloud::start(polls);
        let out = enrol(&sb, &cloud, "\n");
        assert_ne!(out.status.code(), Some(OK), "{}", text(&out));
        assert!(text(&out).contains(says), "{}", text(&out));
        assert!(!sb.home.join(".moat/delivery.yaml").exists());
        assert!(!delivery(&sb).join("cloud.token").exists());
    }
}

#[test]
fn slow_down_is_followed_and_the_sign_in_completes() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![json!({ "slow_down": { "interval": 2 } }), enrolled()]);
    let out = enrol(&sb, &cloud, "y\n");
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(cloud.got("/v1/enrol/poll").len(), 2);
}

/// Saying no at the privacy screen keeps nothing and revokes the token.
#[test]
fn no_at_the_privacy_screen_keeps_nothing() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![enrolled()]);
    let out = enrol(&sb, &cloud, "n\n");
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(text(&out).contains("nothing was kept"), "{}", text(&out));
    assert!(!sb.home.join(".moat/delivery.yaml").exists());
    assert!(!delivery(&sb).join("cloud.token").exists());
    assert_eq!(
        cloud.got("/v1/machines/leave").len(),
        1,
        "the token is revoked"
    );
}

#[test]
fn enrol_and_leave_refuse_without_a_terminal() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    for args in [
        &["cloud", "enrol", "acme-labs", "--no-browser"][..],
        &["cloud", "enrol", "acme-labs", "--pair", "7KQM-4TXD"],
        &["cloud", "leave"],
    ] {
        let out = sb.moat(args);
        assert_ne!(out.status.code(), Some(OK), "{args:?}: {}", text(&out));
        assert!(
            text(&out).contains("must be run by a person"),
            "{}",
            text(&out)
        );
        // Errors name the command people type, as every other line does.
        let error = String::from_utf8_lossy(&out.stderr);
        let command = format!("openmoat: `openmoat {} {}`", args[0], args[1]);
        assert!(error.starts_with(&command), "{error}");
    }
}

#[test]
fn status_says_when_the_machine_is_not_enrolled() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let json = status(&sb);
    assert_eq!(json["enrolled"], false);
    assert_eq!(json["sink"], Value::Null);
    let out = sb.moat(&["cloud", "status"]);
    assert!(stdout(&out).contains("not enrolled"), "{}", text(&out));
}

/// An org key that is not 64 hex digits is refused before any request.
#[test]
fn a_bad_organisation_key_is_refused_before_any_request() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![enrolled()]);
    let key = sb.home.join("org.key");
    std::fs::write(&key, "not a key\n").unwrap();
    let key = key.to_string_lossy().into_owned();
    let out = enrol_with(&sb, &cloud, &["--org-key", &key], "y\n");
    assert_ne!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(text(&out).contains("organisation key"), "{}", text(&out));
    assert!(cloud.got("/v1/enrol/start").is_empty());
}

/// ADR-156: a company that keeps its own key (`customer_held`) and has not
/// installed it is refused with the fix, and the token is revoked; with the
/// file an administrator installed, the sign-in goes through and says so.
#[test]
fn a_company_key_is_read_from_the_system_file_or_refused() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let customer = || enrolled_as(&json!({ "key_mode": "customer_held" }));
    let cloud = FakeCloud::start(vec![customer()]);
    let out = enrol(&sb, &cloud, "y\n");
    assert_ne!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains(
            "Ask your admin to install the organisation key, or run with --org-key <file>"
        ),
        "{}",
        text(&out)
    );
    assert_eq!(
        cloud.got("/v1/machines/leave").len(),
        1,
        "the token is revoked"
    );
    assert!(!sb.home.join(".moat/delivery.yaml").exists());

    let rel = if cfg!(windows) {
        "ProgramData/OpenMoat/org.key"
    } else if cfg!(target_os = "macos") {
        "Library/Application Support/OpenMoat/org.key"
    } else {
        "etc/openmoat/org.key"
    };
    let file = sb.home.join("system").join(rel);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!("{}\n", org_key())).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |m| std::fs::Permissions::from_mode(m);
        std::fs::set_permissions(file.parent().unwrap(), mode(0o700)).unwrap();
        std::fs::set_permissions(&file, mode(0o600)).unwrap();
    }
    let cloud = FakeCloud::start(vec![customer()]);
    let out = enrol(&sb, &cloud, "y\n");
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("(held by your company; Cloud never has it)"),
        "{}",
        text(&out)
    );
    let kept = std::fs::read_to_string(delivery(&sb).join("cloud-org.key")).unwrap();
    assert_eq!(kept.trim(), org_key());
    assert_eq!(status(&sb)["key_mode"], "customer_held");
}
