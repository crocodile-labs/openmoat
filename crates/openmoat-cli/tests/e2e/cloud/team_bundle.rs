//! `openmoat team join|update --from <url>` (ADR-155) against the fake Cloud
//! and hostile servers: what is installed, refused and reported, that
//! `--fetch-only` changes no rule, and where the machine token goes.

mod hostile;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::{FakeCloud, enrol, enrolled, machine_token};
use crate::common::{OK, Sandbox, USAGE, output, text};
use crate::team_mode::{MORE_RULES, RULES, hex, join, keypair, publish, signer, team_key};
use openmoat_protocol::report::TeamApplyReport;
use openmoat_protocol::team::TeamBundleDescriptor;

/// The folder of the fake's descriptor.
const FOLDER: &str = "/v1/team-bundle/";
const REPORTS: &str = "/v1/team-reports";
const MANIFEST: &str = "openmoat-team.yaml";
const SIGNATURE: &str = "openmoat-team.yaml.sig";

/// The paths the fake serves as files: status, extra header lines and body.
pub(super) type Files = Arc<Mutex<BTreeMap<String, (u16, String, Vec<u8>)>>>;

/// The fake's whole answer for `path`: a file, or a `404` under [`FOLDER`].
pub(super) fn answer(files: &Files, path: &str) -> Option<Vec<u8>> {
    let file = files.lock().unwrap().get(path).cloned();
    let (status, extra, bytes) = match file {
        Some(file) => file,
        None if path.starts_with(FOLDER) => (404, String::new(), Vec::new()),
        None => return None,
    };
    let length = bytes.len();
    let head = format!("HTTP/1.1 {status} OK\r\n{extra}Content-Length: {length}\r\n\r\n");
    Some([head.as_bytes(), &bytes].concat())
}

fn url(cloud: &FakeCloud) -> String {
    format!("{}{FOLDER}descriptor.json", cloud.api())
}

fn put(cloud: &FakeCloud, name: &str, status: u16, extra: &str, bytes: &[u8]) {
    cloud.files.lock().unwrap().insert(
        format!("{FOLDER}{name}"),
        (status, extra.to_owned(), bytes.to_vec()),
    );
}

/// The descriptor of the bundle in `folder` at `serial`.
fn describe(folder: &Path, serial: u64) -> Value {
    let file = |name: &str| {
        let bytes = std::fs::read(folder.join(name)).unwrap_or_default();
        json!({ "path": name, "sha256": hex(&bytes) })
    };
    let descriptor = json!({
        "v": "1.0", "team": "acme", "serial": serial,
        "manifest": file(MANIFEST), "signature": file(SIGNATURE), "files": [file("policy.yaml")]
    });
    serde_json::from_value::<TeamBundleDescriptor>(descriptor.clone()).unwrap();
    descriptor
}

/// Serve the bundle in `folder`, and nothing served before.
fn serve(cloud: &FakeCloud, folder: &Path, serial: u64) {
    cloud.files.lock().unwrap().clear();
    offer(cloud, &describe(folder, serial));
    for name in [MANIFEST, SIGNATURE, "policy.yaml"] {
        if let Ok(bytes) = std::fs::read(folder.join(name)) {
            put(cloud, name, 200, "", &bytes);
        }
    }
}

fn offer(cloud: &FakeCloud, descriptor: &Value) {
    put(
        cloud,
        "descriptor.json",
        200,
        "",
        descriptor.to_string().as_bytes(),
    );
}

/// A machine enrolled with a fake Cloud whose accepted sink shares `share`,
/// and the team's key; `None` without ssh-keygen.
fn machine(share: &str) -> Option<(Sandbox, FakeCloud, PathBuf)> {
    let (sb, key) = team_key()?;
    let cloud = FakeCloud::start(vec![enrolled()]);
    let out = enrol(&sb, &cloud, "\n");
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let path = sb.home.join(".moat/delivery.yaml");
    let yaml = std::fs::read_to_string(&path).unwrap();
    let shared = yaml.replace("share: []", &format!("share: [{share}]"));
    std::fs::write(&path, shared).unwrap();
    let out = sb.moat_approving(&["doctor", "--accept"]);
    assert!(text(&out).contains("re-pinned"), "{}", text(&out));
    Some((sb, cloud, key))
}

/// [`machine`] sharing `team`, in the team at serial 1 from Cloud.
fn member() -> Option<(Sandbox, FakeCloud, PathBuf)> {
    let (sb, cloud, key) = machine("team")?;
    serve(&cloud, &publish(&sb.home, "v1", 1, RULES, &key), 1);
    let out = join_from(&sb, &url(&cloud), &key);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    Some((sb, cloud, key))
}

fn join_from(sb: &Sandbox, url: &str, key: &Path) -> Output {
    sb.moat_as_person(&["team", "join", "--from", url, "--signer", &signer(key)])
}

fn update_from(sb: &Sandbox, cloud: &FakeCloud) -> Output {
    sb.moat_as_person(&["team", "update", "--from", &url(cloud)])
}

/// As a scheduled job runs it: no terminal. Where these tests themselves run
/// under an agent the command refuses that, so there it runs as a person.
fn fetch_only(sb: &Sandbox, cloud: &FakeCloud) -> Output {
    let url = url(cloud);
    let args = ["team", "update", "--from", url.as_str(), "--fetch-only"];
    let out = sb.moat(&args);
    if text(&out).contains("not by an agent") {
        return sb.moat_as_person(&args);
    }
    out
}

/// The outcomes reported, each a whole `TeamApplyReport` with the machine's
/// token: `(serial, outcome)`.
fn reported(cloud: &FakeCloud) -> Vec<(u64, Value)> {
    let bearer = format!("Bearer {}", machine_token());
    cloud
        .got(REPORTS)
        .into_iter()
        .map(|got| {
            assert_eq!(got.authorization.as_deref(), Some(bearer.as_str()));
            serde_json::from_value::<TeamApplyReport>(got.body.clone()).unwrap();
            assert_eq!(
                (&got.body["machine"], &got.body["team"]),
                (&json!("m_01hx"), &json!("acme"))
            );
            (
                got.body["serial"].as_u64().unwrap(),
                got.body["outcome"].clone(),
            )
        })
        .collect()
}

fn failed(reason: &str) -> Value {
    json!({ "failed": { "reason": reason } })
}

/// Every file the lock pins or the guard reads of the team, and the lock.
fn in_force(sb: &Sandbox) -> Vec<Vec<u8>> {
    [
        "policy.lock",
        "team.json",
        "team/openmoat-team.yaml",
        "team/openmoat-team.yaml.sig",
        "team/allowed_signers",
        "team/rules/policy.yaml",
    ]
    .iter()
    .map(|name| {
        std::fs::read(sb.home.join(".moat").join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    })
    .collect()
}

#[test]
fn a_machine_joins_and_updates_from_cloud_and_says_so() {
    let Some((sb, cloud, key)) = member() else {
        return;
    };
    let project = sb.project();
    let (verdict, reason) = sb.guard_bash("s1", &project, "make deploy prod");
    assert_eq!(verdict, "deny", "{reason}");
    let bearer = format!("Bearer {}", machine_token());
    for name in ["descriptor.json", MANIFEST, SIGNATURE, "policy.yaml"] {
        let got = cloud.got(&format!("{FOLDER}{name}"));
        assert_eq!(got.len(), 1, "{name}");
        assert_eq!(got[0].authorization.as_deref(), Some(bearer.as_str()));
    }

    serve(&cloud, &publish(&sb.home, "v2", 2, MORE_RULES, &key), 2);
    let out = update_from(&sb, &cloud);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(sb.guard_bash("s1", &project, "make release").0, "ask");

    // The older bundle again: refused. With no argument, nothing is fetched.
    serve(&cloud, &sb.home.join("v1"), 1);
    let out = update_from(&sb, &cloud);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(text(&out).contains("not above"), "{}", text(&out));
    let asked = cloud.got(&format!("{FOLDER}descriptor.json")).len();
    let out = sb.moat_as_person(&["team", "update"]);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(text(&out).contains("--from"), "{}", text(&out));
    assert_eq!(cloud.got(&format!("{FOLDER}descriptor.json")).len(), asked);

    // One that widens waits for the person's answer.
    serve(&cloud, &publish(&sb.home, "v3", 3, RULES, &key), 3);
    let out = update_from(&sb, &cloud);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert_eq!(sb.guard_bash("s1", &project, "make release").0, "ask");
    let out = sb.moat_approving(&["team", "update", "--from", &url(&cloud)]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(sb.guard_bash("s1", &project, "make release").0, "defer");

    assert_eq!(
        reported(&cloud),
        [
            (1, json!("accepted")),
            (2, json!("accepted")),
            (1, failed("serial_not_newer")),
            (3, failed("refused_by_person")),
            (3, json!("accepted")),
        ]
    );
}

#[test]
fn fetch_only_changes_no_rule_and_a_person_installs_what_waits() {
    let Some((sb, cloud, key)) = member() else {
        return;
    };
    let project = sb.project();
    let before = in_force(&sb);
    serve(&cloud, &publish(&sb.home, "v2", 2, MORE_RULES, &key), 2);
    for _ in 0..2 {
        let out = fetch_only(&sb, &cloud);
        assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
        assert!(text(&out).contains("waits for you"), "{}", text(&out));
        assert_eq!(in_force(&sb), before);
        assert_eq!(sb.guard_bash("s1", &project, "make release").0, "defer");
    }
    // The second run saw that it waits already.
    assert_eq!(cloud.got(&format!("{FOLDER}policy.yaml")).len(), 2);
    let inventory = crate::common::json(&sb.moat(&["inventory"]));
    assert_eq!(inventory["policy"]["team"]["serial"], 1);
    assert_eq!(inventory["policy"]["team"]["pending_serial"], 2);

    // An older bundle does not take the waiting one's place.
    serve(&cloud, &sb.home.join("v1"), 1);
    assert_eq!(fetch_only(&sb, &cloud).status.code(), Some(OK));
    let pending = sb.home.join(".moat/team/pending");
    assert!(pending.join(MANIFEST).is_file());

    // Changed on disk while it waits: refused, nothing is installed, and the
    // next fetch gets it anew.
    std::fs::write(pending.join("policy.yaml"), "version: 1\n").unwrap();
    let out = sb.moat_as_person(&["team", "update"]);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert_eq!(in_force(&sb), before);
    assert!(!pending.exists());
    serve(&cloud, &sb.home.join("v2"), 2);
    let out = fetch_only(&sb, &cloud);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));

    // Installing needs a terminal; then the same bundle goes in, and waits no more.
    assert_eq!(sb.moat(&["team", "update"]).status.code(), Some(USAGE));
    let out = sb.moat_as_person(&["team", "update"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(sb.guard_bash("s1", &project, "make release").0, "ask");
    assert!(!pending.exists());

    assert_eq!(
        reported(&cloud),
        [
            (1, json!("accepted")),
            (2, json!("fetched")),
            (2, json!("pending_acceptance")),
            (1, json!("accepted")),
            (2, failed("digest_mismatch")),
            (2, json!("fetched")),
            (2, json!("accepted")),
        ]
    );
}

/// The team's key comes from the person: a bundle Cloud signed itself is no
/// team's, and joining needs `--signer`.
#[test]
fn joining_from_cloud_needs_the_persons_key() {
    let Some((sb, cloud, key)) = machine("team") else {
        return;
    };
    let mallory = keypair(&sb.home.join("keys"), "mallory").unwrap();
    serve(&cloud, &publish(&sb.home, "forged", 1, RULES, &mallory), 1);
    let out = join_from(&sb, &url(&cloud), &key);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(!sb.home.join(".moat/team.json").exists());
    assert_eq!(reported(&cloud), [(1, failed("wrong_signer"))]);

    let url = url(&cloud);
    let unsigned = sb.moat_as_person(&["team", "join", "--from", &url]);
    assert_eq!(unsigned.status.code(), Some(USAGE));
    assert!(text(&unsigned).contains("--signer"), "{}", text(&unsigned));
    let scripted = sb.moat(&["team", "join", "--from", &url, "--signer", &signer(&key)]);
    assert!(
        text(&scripted).contains("must be run by a person"),
        "{}",
        text(&scripted)
    );
    // The scheduled fetch is for a machine that joined.
    let out = fetch_only(&sb, &cloud);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(text(&out).contains("no team is joined"), "{}", text(&out));
}

/// Another host is a plain folder over HTTP: it gets no token, and Cloud is
/// not told about its bundles. Neither is it without `team` in `share:`.
#[test]
fn the_token_and_the_reports_stay_with_the_enrolled_cloud() {
    let Some((sb, cloud, key)) = machine("team") else {
        return;
    };
    let elsewhere = FakeCloud::start(Vec::new());
    serve(&elsewhere, &publish(&sb.home, "v1", 1, RULES, &key), 1);
    let out = join_from(&sb, &url(&elsewhere), &key);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    serve(&elsewhere, &publish(&sb.home, "v2", 2, MORE_RULES, &key), 2);
    assert_eq!(fetch_only(&sb, &elsewhere).status.code(), Some(OK));
    let out = sb.moat_as_person(&["team", "update"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let got = elsewhere.got.lock().unwrap().clone();
    assert!(got.len() >= 8, "{got:?}");
    assert!(got.iter().all(|g| g.authorization.is_none()), "{got:?}");
    assert!(elsewhere.got(REPORTS).is_empty() && cloud.got(REPORTS).is_empty());

    let Some((sb, cloud, key)) = machine("sessions") else {
        return;
    };
    serve(&cloud, &publish(&sb.home, "v1", 1, RULES, &key), 1);
    let out = join_from(&sb, &url(&cloud), &key);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(cloud.got(REPORTS).is_empty());
}

/// Over a drifted lock nothing is fetched but what Cloud offers, and it is
/// told which drifted: the bundle, or another pinned file.
#[test]
fn a_drifted_machine_fetches_nothing_and_says_so() {
    let Some((sb, cloud, key)) = member() else {
        return;
    };
    serve(&cloud, &publish(&sb.home, "v2", 2, MORE_RULES, &key), 2);
    let rules = sb.home.join(".moat/team/rules/policy.yaml");
    let policy = sb.home.join(".moat/policy.yaml");
    for file in [&rules, &policy] {
        let intact = std::fs::read(file).unwrap();
        std::fs::write(file, [&intact[..], b"# changed\n"].concat()).unwrap();
        let out = fetch_only(&sb, &cloud);
        assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
        assert!(text(&out).contains("drift"), "{}", text(&out));
        assert!(!sb.home.join(".moat/team/pending").exists());
        std::fs::write(file, intact).unwrap();
    }
    assert_eq!(
        reported(&cloud),
        [
            (1, json!("accepted")),
            (1, json!("drifted")),
            (2, failed("lock_drift")),
        ]
    );
}

/// With the possession gate on, an update that widens and leaving ask for a
/// code; an update that only narrows does not.
#[test]
fn a_widening_update_and_leaving_ask_for_the_gates_code() {
    let Some((sb, key)) = team_key() else {
        return;
    };
    let v1 = publish(&sb.home, "v1", 1, RULES, &key);
    let out = join(&sb, &v1, &key);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    crate::gate::enrol(&sb);
    let server = FakeCloud::start(Vec::new());
    let from = url(&server);
    let update = ["team", "update", "--from", from.as_str()];
    let project = sb.project();

    serve(&server, &publish(&sb.home, "v2", 2, MORE_RULES, &key), 2);
    let out = crate::gate::at(&sb, 59, &update, None);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(!text(&out).contains("authenticator"), "{}", text(&out));

    serve(&server, &publish(&sb.home, "v3", 3, RULES, &key), 3);
    let wrong = crate::gate::at(&sb, 59, &update, Some("y\n000000\n"));
    assert_eq!(wrong.status.code(), Some(USAGE), "{}", text(&wrong));
    assert_eq!(sb.guard_bash("s1", &project, "make release").0, "ask");
    let typed = format!("y\n{}\n", crate::gate::AT_59);
    let out = crate::gate::at(&sb, 59, &update, Some(&typed));
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(sb.guard_bash("s1", &project, "make release").0, "defer");

    let leave = ["team", "leave"];
    let wrong = crate::gate::at(&sb, 89, &leave, Some("y\n000000\n"));
    assert_eq!(wrong.status.code(), Some(USAGE), "{}", text(&wrong));
    assert_eq!(sb.guard_bash("s1", &project, "make deploy").0, "deny");
    let typed = format!("y\n{}\n", crate::gate::AT_89);
    let out = crate::gate::at(&sb, 89, &leave, Some(&typed));
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let rows = crate::gate::ledger(&sb);
    assert!(
        rows.contains("from serial 2 to 3") && rows.contains("left team `acme`"),
        "{rows}"
    );
}

/// The addresses that are never asked, and arguments that do not go together.
#[test]
fn an_address_is_https_or_this_machine() {
    let Some((sb, key)) = team_key() else {
        return;
    };
    for url in [
        "http://acme.example/descriptor.json",
        "https://acme.example/descriptor.json?t=1",
        "ftp://acme.example/descriptor.json",
    ] {
        let out = join_from(&sb, url, &key);
        assert_eq!(out.status.code(), Some(USAGE), "{url}: {}", text(&out));
    }
    let from = "https://acme.example/descriptor.json";
    for args in [
        vec!["team", "join", "--signer", "x"],
        vec!["team", "join", "folder", "--from", from, "--signer", "x"],
        vec!["team", "update", "folder", "--from", from],
        vec!["team", "update", "--fetch-only"],
    ] {
        let out = output(sb.command().args(&args), None);
        assert_eq!(out.status.code(), Some(USAGE), "{args:?}: {}", text(&out));
        assert!(text(&out).contains("--from"), "{args:?}: {}", text(&out));
    }
}
