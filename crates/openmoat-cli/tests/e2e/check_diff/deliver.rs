//! `openmoat policy check-diff --deliver <file>` (ADR-153 decision 9): CI
//! sends the merge check's result to a fake OpenMoat Cloud on loopback. What
//! is asked of it (path, headers), what the body holds and does not, and that
//! nothing is sent, and the exit code stays check-diff's own, when the file
//! does not list `check_diff`, a variable is missing or Cloud refuses. Like
//! the Cloud tests, these need a sandbox that lets them bind a port.

use std::io::{Read, Write as _};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use openmoat_protocol::report::CheckDiffReport;
use serde_json::Value;

use crate::common::{DENY, OK, REVIEW, Sandbox, output, stderr, text};

const TOKEN_ENV: &str = "OPENMOAT_CLOUD_TOKEN";
const KEY_ENV: &str = "OPENMOAT_CLOUD_REPOSITORY_KEY";

/// The repository key derived from organisation key `0x07` * 32 and salt
/// `0x09` * 32, and the hash it makes of `github.com/acme/api`: the
/// protocol crate's vector, which a machine with that key and salt makes too.
const KEY_HEX: &str = "e6ab1b3aa0f9b4d921b3bc5c6f3a187a101bc4632a0776d76bff7e8974106d0d";
const REPOSITORY: &str = "eac09ff29904bf218eebaaca24b24ba59b3b7cfc7967eda902bdb27c11a9eac1";

/// A change to a secrets file: denied.
const SECRETS_EDIT: &str = "--- a/deploy/.env\n+++ b/deploy/.env\n\
                             @@ -1 +1 @@\n-A=1\n+A=2\n";

/// A made-up CI token, built at run time.
fn token() -> String {
    ["ci", &"Rq4".repeat(12)].join("_")
}

/// One request the fake received.
#[derive(Debug, Clone)]
struct Got {
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Got {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// A Cloud that answers every request with `status` and keeps it.
struct FakeCloud {
    port: u16,
    got: Arc<Mutex<Vec<Got>>>,
}

impl FakeCloud {
    fn answering(status: u16) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let got = Arc::new(Mutex::new(Vec::new()));
        let kept = got.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                stream
                    .set_read_timeout(Some(Duration::from_secs(20)))
                    .unwrap();
                let Some((head, body)) = read(&mut stream) else {
                    continue;
                };
                let mut lines = head.lines();
                let path = lines
                    .next()
                    .and_then(|l| l.split(' ').nth(1))
                    .unwrap_or_default()
                    .to_owned();
                let headers = lines
                    .filter_map(|l| l.split_once(':'))
                    .map(|(n, v)| (n.trim().to_owned(), v.trim().to_owned()))
                    .collect();
                kept.lock().unwrap().push(Got {
                    path,
                    headers,
                    body,
                });
                let answer = "{\"accepted\":true}";
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    answer.len()
                );
            }
        });
        Self { port, got }
    }

    fn got(&self) -> Vec<Got> {
        self.got.lock().unwrap().clone()
    }
}

fn read(stream: &mut impl Read) -> Option<(String, Vec<u8>)> {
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
        .find_map(|l| {
            l.split_once(':')
                .filter(|(n, _)| n.eq_ignore_ascii_case("content-length"))
                .map(|(_, v)| v.trim().to_owned())
        })
        .and_then(|v| v.parse().ok())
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

/// A repository whose `origin` is `github.com/acme/api`, with a delivery file
/// whose Cloud sink at `cloud` shares `share`; the file's path.
fn repository(sb: &Sandbox, cloud: &FakeCloud, share: &str) -> (PathBuf, PathBuf) {
    let project = sb.project();
    std::fs::write(
        project.join(".git/config"),
        "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = git@github.com:Acme/API.git\n",
    )
    .unwrap();
    let file = project.join("openmoat-ci.yaml");
    std::fs::write(
        &file,
        format!(
            "version: 1\nmachine: ci\nsinks:\n  - id: cloud\n    cloud: http://127.0.0.1:{}\n    \
             org: acme-labs\n    share: [{share}]\n",
            cloud.port
        ),
    )
    .unwrap();
    (project, file)
}

/// `check-diff --deliver <file>` in `project` on `diff`, with `env` set.
fn check(
    sb: &Sandbox,
    project: &Path,
    file: &Path,
    diff: &str,
    env: &[(&str, &str)],
) -> std::process::Output {
    let mut cmd = sb.command();
    cmd.current_dir(project)
        .args(["policy", "check-diff", "--format", "json", "--deliver"])
        .arg(file);
    for (name, value) in env {
        cmd.env(name, value);
    }
    output(&mut cmd, Some(diff))
}

/// `value` against the generated schema's top level and its `$defs`: every
/// required field, no other, each string field's pattern, each rule count's
/// fields.
fn fits_schema(value: &Value) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/protocol/v1/check-diff-report.schema.json"
    );
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(schema["additionalProperties"], false);
    let object = value.as_object().unwrap();
    let properties = schema["properties"].as_object().unwrap();
    for key in object.keys() {
        assert!(properties.contains_key(key), "{key} is not in the schema");
    }
    for key in schema["required"].as_array().unwrap() {
        assert!(object.contains_key(key.as_str().unwrap()), "{key} missing");
    }
    let def = |reference: &Value| {
        let name = reference.as_str().unwrap().trim_start_matches("#/$defs/");
        schema["$defs"][name].clone()
    };
    for (key, property) in properties {
        if let Some(reference) = property.get("$ref") {
            let pattern = def(reference)["pattern"].as_str().unwrap().to_owned();
            let text = value[key].as_str().unwrap();
            assert!(
                regex::Regex::new(&pattern).unwrap().is_match(text),
                "{key}: {text} does not match {pattern}"
            );
        }
    }
    let rule_count = def(&serde_json::json!("#/$defs/RuleCount"));
    let fields = rule_count["properties"].as_object().unwrap();
    for rule in value["rules"].as_array().unwrap() {
        let rule = rule.as_object().unwrap();
        assert_eq!(rule.len(), fields.len(), "{rule:?}");
        assert!(rule.keys().all(|k| fields.contains_key(k)), "{rule:?}");
    }
}

#[test]
fn the_result_goes_to_cloud_as_counts_with_the_ci_token() {
    let sb = Sandbox::bare(&[]);
    let cloud = FakeCloud::answering(202);
    let (project, file) = repository(&sb, &cloud, "check_diff");
    let token = token();
    let out = check(
        &sb,
        &project,
        &file,
        SECRETS_EDIT,
        &[(TOKEN_ENV, &token), (KEY_ENV, KEY_HEX)],
    );
    assert_eq!(out.status.code(), Some(DENY), "{}", text(&out));
    assert!(
        stderr(&out).contains("check-diff result sent to OpenMoat Cloud"),
        "{}",
        text(&out)
    );

    let got = cloud.got();
    assert_eq!(got.len(), 1, "{got:?}");
    let request = &got[0];
    assert_eq!(request.path, "/v1/ci/check-diff");
    assert_eq!(
        request.header("Authorization"),
        Some(format!("Bearer {token}").as_str())
    );
    assert_eq!(request.header("Content-Type"), Some("application/json"));

    // The rule ids the check printed, and no more.
    let printed = crate::common::json(&out);
    let mut rules: Vec<String> = printed["findings"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|f| f["rules"].as_array().unwrap().clone())
        .map(|r| r.as_str().unwrap().to_owned())
        .collect();
    rules.sort();
    rules.dedup();
    let report: CheckDiffReport = openmoat_protocol::read_message(&request.body).unwrap();
    assert_eq!(report.repository.as_str(), REPOSITORY);
    assert_eq!((report.deny, report.review, report.widens), (1, 0, 0));
    let sent_rules: Vec<&str> = report.rules.iter().map(|r| r.rule.as_str()).collect();
    assert_eq!(sent_rules, rules, "{printed:#}");
    assert!(report.rules.iter().all(|r| r.count == 1));
    assert_eq!(report.policy_sha256.as_str().len(), 64);

    let body: Value = serde_json::from_slice(&request.body).unwrap();
    fits_schema(&body);
    let sent = body.to_string();
    for absent in ["deploy", ".env", "A=2", "\"line\"", "\"path\"", "reason"] {
        assert!(!sent.contains(absent), "{absent} in {sent}");
    }
}

#[test]
fn a_file_without_check_diff_sends_nothing_and_says_why() {
    let sb = Sandbox::bare(&[]);
    let cloud = FakeCloud::answering(202);
    let (project, file) = repository(&sb, &cloud, "sessions");
    let token = token();
    let out = check(
        &sb,
        &project,
        &file,
        SECRETS_EDIT,
        &[(TOKEN_ENV, &token), (KEY_ENV, KEY_HEX)],
    );
    assert_eq!(out.status.code(), Some(DENY), "{}", text(&out));
    let err = stderr(&out);
    assert!(
        err.contains("not sent") && err.contains("`check_diff`"),
        "{err}"
    );
    assert!(cloud.got().is_empty());
}

#[test]
fn a_missing_variable_is_named_and_nothing_is_sent() {
    let sb = Sandbox::bare(&[]);
    let cloud = FakeCloud::answering(202);
    let (project, file) = repository(&sb, &cloud, "check_diff");
    let harmless = "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-a\n+b\n";
    let out = check(&sb, &project, &file, harmless, &[(KEY_ENV, KEY_HEX)]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(stderr(&out).contains(TOKEN_ENV), "{}", text(&out));

    let token = token();
    let out = check(&sb, &project, &file, harmless, &[(TOKEN_ENV, &token)]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(stderr(&out).contains(KEY_ENV), "{}", text(&out));
    assert!(cloud.got().is_empty());
}

/// With `--base`, the file is read as the base revision has it: a change that
/// adds the file, or turns `check_diff` on and points the sink at its own
/// Cloud, sends nothing.
#[test]
fn the_change_under_review_cannot_turn_sending_on() {
    let sb = Sandbox::bare(&[]);
    let cloud = FakeCloud::answering(202);
    let repo = sb.home.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let sink = |share: &str| {
        format!(
            "version: 1\nmachine: ci\nsinks:\n  - id: cloud\n    cloud: http://127.0.0.1:{}\n    \
             org: acme-labs\n    share: [{share}]\n",
            cloud.port
        )
    };
    super::git(&repo, &["init", "-q", "--template="]);
    super::write(&repo, "src/lib.rs", "a\n");
    super::git(&repo, &["add", "-A"]);
    super::git(&repo, &["commit", "-q", "-m", "base"]);
    super::git(&repo, &["checkout", "-q", "-b", "adds"]);
    super::write(&repo, "ci/openmoat.yaml", &sink("check_diff"));
    super::git(&repo, &["add", "-A"]);
    super::git(&repo, &["commit", "-q", "-m", "adds the file"]);
    super::git(&repo, &["checkout", "-q", "main"]);
    super::write(&repo, "ci/openmoat.yaml", &sink("sessions"));
    super::git(&repo, &["add", "-A"]);
    super::git(&repo, &["commit", "-q", "-m", "the file, check_diff off"]);
    super::git(&repo, &["checkout", "-q", "-b", "turns-on"]);
    super::write(&repo, "ci/openmoat.yaml", &sink("check_diff"));
    super::git(&repo, &["commit", "-q", "-am", "turns check_diff on"]);

    let token = token();
    for (base, head, why) in [
        ("main~1", "adds", "does not exist at"),
        ("main", "turns-on", "`check_diff`"),
    ] {
        let mut cmd = sb.command();
        super::in_repo(&mut cmd, &repo)
            .args(["policy", "check-diff", "--base", base, "--head", head])
            .args(["--format", "json", "--deliver", "ci/openmoat.yaml"])
            .env(TOKEN_ENV, &token)
            .env(KEY_ENV, KEY_HEX);
        let out = output(&mut cmd, None);
        assert!(
            matches!(out.status.code(), Some(OK | REVIEW)),
            "{head}: {}",
            text(&out)
        );
        let err = stderr(&out);
        assert!(
            err.contains("not sent") && err.contains(why),
            "{head}: {err}"
        );
    }
    assert!(cloud.got().is_empty());
}

#[test]
fn cloud_refusing_is_one_line_and_leaves_the_exit_code() {
    let sb = Sandbox::bare(&[]);
    let cloud = FakeCloud::answering(401);
    let (project, file) = repository(&sb, &cloud, "check_diff");
    let token = token();
    let out = check(
        &sb,
        &project,
        &file,
        SECRETS_EDIT,
        &[(TOKEN_ENV, &token), (KEY_ENV, KEY_HEX)],
    );
    assert_eq!(out.status.code(), Some(DENY), "{}", text(&out));
    let err = stderr(&out);
    let line = err
        .lines()
        .find(|l| l.contains("not sent"))
        .unwrap_or_else(|| panic!("{err}"));
    assert!(
        line.contains("HTTP 401") && line.contains(TOKEN_ENV),
        "{line}"
    );
    assert!(!err.contains(&token), "{err}");
    assert_eq!(cloud.got().len(), 1);
}
