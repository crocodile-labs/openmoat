//! The Cloud sink's inventory snapshot (ADR-172) against the fake Cloud: an
//! enrolment turns it on and the privacy screen and `doctor --accept` name
//! it; what is sent reads as the protocol's `InventorySnapshot` and holds no
//! path, home directory or token; a sink enrolled before it existed sends
//! none until a person turns it on and accepts the change; a machine
//! enrolled while Cloud read an older version sends the newer version's
//! fields once Cloud reads it (ADR-173).

use std::thread;
use std::time::Duration;

use openmoat_protocol::inventory::InventorySnapshot;

use super::{
    FakeCloud, Got, enrol, enrolled, first_batch_with_events, flush_when_free, machine_token,
    org_key, status,
};
use crate::common::{OK, Sandbox, bash_payload, text};
use crate::hosts::dir_of;
use openmoat_hosts::Host;

const INVENTORY: &str = "/v1/inventory";

/// What `doctor --accept` says the inventory sends.
const NAMED: &str = "  + inventory: which agents are installed and how they are protected";

/// The snapshots the fake received, waiting up to 20 seconds for the first.
fn snapshots(cloud: &FakeCloud) -> Vec<Got> {
    let started = std::time::Instant::now();
    loop {
        let got = cloud.got(INVENTORY);
        if !got.is_empty() || started.elapsed() > Duration::from_secs(20) {
            return got;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn an_enrolled_machine_sends_its_agents_and_no_path() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![enrolled()]);
    let out = enrol(&sb, &cloud, "\n");
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let yaml = std::fs::read_to_string(sb.home.join(".moat/delivery.yaml")).unwrap();
    assert!(yaml.contains("inventory: true"), "{yaml}");
    // Nothing leaves before a person accepts the sink.
    assert!(cloud.got(INVENTORY).is_empty());
    let out = sb.moat_approving(&["doctor", "--accept"]);
    assert!(text(&out).contains(NAMED), "{}", text(&out));
    sb.guard(
        Host::ClaudeCode.id(),
        &bash_payload("s-inventory", &sb.project(), "git status"),
    );
    let out = flush_when_free(&sb);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let sent = snapshots(&cloud);
    assert!(!sent.is_empty(), "no inventory: {}", text(&out));
    let bearer = format!("Bearer {}", machine_token());
    let home = sb.home.to_string_lossy().into_owned();
    for got in &sent {
        assert_eq!(got.authorization.as_deref(), Some(bearer.as_str()));
        let snapshot: InventorySnapshot = serde_json::from_value(got.body.clone())
            .unwrap_or_else(|e| panic!("not an InventorySnapshot ({e}): {}", got.body));
        assert_eq!(snapshot.machine.as_str(), "m_01hx");
        let agents = got.body["agents"].as_array().cloned().unwrap_or_default();
        assert!(
            agents
                .iter()
                .any(|a| a["agent"] == Host::ClaudeCode.id() && a["present"] == true),
            "{}",
            got.body
        );
        let raw = got.body.to_string();
        for needle in [
            "/Users",
            "/home/",
            "~",
            home.as_str(),
            &home.replace('\\', "\\\\"),
            &machine_token(),
            &org_key(),
        ] {
            assert!(
                !raw.contains(needle),
                "the snapshot carries `{needle}`: {raw}"
            );
        }
    }
}

#[test]
fn an_old_enrolment_sends_no_inventory_until_turned_on() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![enrolled()]);
    let out = enrol(&sb, &cloud, "\n");
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    // The sink as an enrolment before the inventory wrote it.
    let path = sb.home.join(".moat/delivery.yaml");
    let yaml = std::fs::read_to_string(&path).unwrap();
    let old = yaml.replace("    inventory: true\n", "");
    assert_ne!(old, yaml);
    std::fs::write(&path, &old).unwrap();
    let out = sb.moat_approving(&["doctor", "--accept"]);
    assert!(text(&out).contains("re-pinned"), "{}", text(&out));
    assert!(!text(&out).contains("+ inventory"), "{}", text(&out));
    sb.guard(
        Host::ClaudeCode.id(),
        &bash_payload("s-old", &sb.project(), "git status"),
    );
    let out = flush_when_free(&sb);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        first_batch_with_events(&cloud).is_some(),
        "decisions are sent: {}",
        text(&out)
    );
    assert!(cloud.got(INVENTORY).is_empty(), "an inventory was sent");
    // Turned on by a person, it goes once the change is accepted.
    std::fs::write(&path, &yaml).unwrap();
    let out = sb.moat_approving(&["doctor", "--accept"]);
    assert!(text(&out).contains(NAMED), "{}", text(&out));
    let out = flush_when_free(&sb);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        !snapshots(&cloud).is_empty(),
        "no inventory: {}",
        text(&out)
    );
}

/// `openmoat inventory --deliver`, once no other delivery run holds the lock.
fn deliver_when_free(sb: &Sandbox) -> std::process::Output {
    let started = std::time::Instant::now();
    loop {
        let out = sb.moat(&["inventory", "--deliver"]);
        let busy = text(&out).contains("a delivery run is going");
        if !busy || started.elapsed() > Duration::from_secs(30) {
            return out;
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// The last snapshot the fake received, and the installed agent's entry.
fn last_snapshot(cloud: &FakeCloud) -> (serde_json::Value, serde_json::Value) {
    let got = cloud.got(INVENTORY);
    let body = got.last().expect("no inventory was sent").body.clone();
    let agent = body["agents"]
        .as_array()
        .and_then(|agents| {
            agents
                .iter()
                .find(|a| a["agent"] == Host::ClaudeCode.id())
                .cloned()
        })
        .unwrap_or_else(|| panic!("no {} entry: {body}", Host::ClaudeCode.id()));
    (body, agent)
}

#[test]
fn a_machine_enrolled_at_1_2_sends_1_3_fields_once_cloud_reads_1_3() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![enrolled()]);
    cloud.speak("1.2");
    let out = enrol(&sb, &cloud, "\n");
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(status(&sb)["protocol"], "1.2");
    let out = sb.moat_approving(&["doctor", "--accept"]);
    assert!(text(&out).contains("re-pinned"), "{}", text(&out));

    // Cloud still reads 1.2: the snapshot has none of 1.3's fields.
    let out = deliver_when_free(&sb);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let (body, agent) = last_snapshot(&cloud);
    assert_eq!(body["v"], "1.2", "{body}");
    assert!(agent.get("mcp_pinned").is_none(), "{agent}");
    assert_eq!(status(&sb)["protocol"], "1.2");

    // Cloud is upgraded: a person's request asks it at once.
    cloud.speak("1.3");
    let out = deliver_when_free(&sb);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let (body, agent) = last_snapshot(&cloud);
    assert_eq!(body["v"], "1.3", "{body}");
    // `mcp_pinned` is 1.3's, and set for every agent that is present.
    assert!(agent.get("mcp_pinned").is_some(), "{agent}");
    assert_eq!(status(&sb)["protocol"], "1.3");

    // The discovery document is asked with no token.
    let asked = cloud.got("/v1/discovery");
    assert!(!asked.is_empty(), "Cloud was never asked");
    assert!(
        asked.iter().all(|g| g.authorization.is_none()),
        "the discovery request carried a token"
    );
}
