//! Metadata only (ADR-152 decision 4): a metadata-only message never carries
//! the command, a path, a host name, the session id or a secret of the call
//! it describes, and the types refuse a message that tries to.

use openmoat_core::Action;
use serde_json::{Value, json};

use super::samples::{self, HOST, Masker, PATH, SESSION, needles, secret};
use crate::approval::{ApprovalAnswer, ShownText, Verdict};
use crate::decision::{DecisionBatch, MetadataEvent};
use crate::ids::{AgentId, ApproverId, RuleId};
use crate::keyed::{CommandHash, OrgKey, SessionHash};
use crate::version::CURRENT;

fn assert_carries_none(json: &str, what: &str) {
    for needle in needles() {
        assert!(!json.contains(&needle), "{what} carries `{needle}`: {json}");
    }
}

#[test]
fn a_metadata_only_batch_carries_no_text_of_any_call() {
    let json = serde_json::to_string(&samples::metadata_batch()).unwrap();
    assert_carries_none(&json, "the metadata-only batch");
    // The calls are there, as hashes.
    let batch: Value = serde_json::from_str(&json).unwrap();
    let events = batch["events"]["metadata_only"].as_array().unwrap();
    assert_eq!(events.len(), samples::calls().len() + 1);
    for event in &events[..samples::calls().len()] {
        assert_eq!(event["call"]["command"].as_str().unwrap().len(), 64);
        assert_eq!(event["verdict"], "deny");
    }
    assert_eq!(events.last().unwrap()["call"]["command"], Value::Null);
}

#[test]
fn an_approval_request_without_text_carries_none_of_the_call() {
    let json = serde_json::to_string(&samples::approval_request(false)).unwrap();
    assert_carries_none(&json, "the approval request");
}

#[test]
fn every_field_of_a_metadata_event_is_a_closed_shape() {
    let event = serde_json::to_value(samples::metadata_event(Some(&samples::calls()[0]))).unwrap();
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&event), ["call", "id", "rules", "ts_ms", "verdict"]);
    assert_eq!(
        keys(&event["call"]),
        ["agent", "command", "session", "tool_kind"]
    );
}

#[test]
fn a_metadata_event_with_a_text_field_is_refused() {
    let event = serde_json::to_value(samples::metadata_event(Some(&samples::calls()[0]))).unwrap();
    for (at, field) in [
        ("", "command_text"),
        ("", "reasons"),
        ("", "cwd"),
        ("call", "path"),
        ("call", "host"),
    ] {
        let mut bad = event.clone();
        let target = if at.is_empty() {
            &mut bad
        } else {
            &mut bad[at]
        };
        target[field] = json!(PATH);
        assert!(
            serde_json::from_value::<MetadataEvent>(bad).is_err(),
            "`{field}` accepted"
        );
    }
}

#[test]
fn text_does_not_fit_any_metadata_value() {
    let event = serde_json::to_value(samples::metadata_event(Some(&samples::calls()[0]))).unwrap();
    let command = format!("cat {PATH}");
    for (pointer, value) in [
        ("/call/agent", PATH),
        ("/call/agent", HOST),
        ("/call/agent", command.as_str()),
        ("/call/session", SESSION),
        ("/call/command", command.as_str()),
        ("/call/tool_kind", "cat"),
        ("/rules/0", PATH),
        ("/rules/0", "a rule id with spaces"),
        ("/id", HOST),
        ("/verdict", "maybe"),
    ] {
        let mut bad = event.clone();
        *bad.pointer_mut(pointer).unwrap() = json!(value);
        assert!(
            serde_json::from_value::<MetadataEvent>(bad).is_err(),
            "{pointer} = {value} accepted"
        );
    }
    assert!(RuleId::new(PATH).is_err());
    assert!(RuleId::new(&secret()).is_err(), "a token has capitals");
    assert!(AgentId::known("../etc").is_err());
}

#[test]
fn a_rejected_value_is_not_echoed_in_the_error() {
    let error = RuleId::new(&format!("x {}", secret()))
        .unwrap_err()
        .to_string();
    assert!(!error.contains(&secret()), "{error}");
    let bad = json!({ "v": "1.0", "machine": format!("{} {PATH}", secret()) });
    let error = serde_json::from_value::<DecisionBatch>(bad)
        .unwrap_err()
        .to_string();
    assert!(!error.contains(&secret()), "{error}");
}

#[test]
fn keyed_hashes_group_equal_calls_and_need_the_key() {
    let calls = samples::calls();
    let (a, b) = (&calls[0], &calls[1]);
    let key = samples::key();
    let other = OrgKey::new(&[8; OrgKey::LEN]);
    let hash = |k: &OrgKey, c: &Action| CommandHash::of(k, c).unwrap();
    assert_eq!(hash(&key, a), hash(&key, a), "equal calls hash equal");
    assert_ne!(hash(&key, a), hash(&key, b));
    assert_ne!(hash(&key, a), hash(&other, a), "another key, another hash");
    let session = SessionHash::of(&key, SESSION).unwrap();
    assert_eq!(session, SessionHash::of(&key, SESSION).unwrap());
    assert_ne!(session, SessionHash::of(&other, SESSION).unwrap());
    // Domain-separated: a session id equal to a call's JSON hashes apart.
    let json = serde_json::to_string(a).unwrap();
    assert_ne!(
        SessionHash::of(&key, &json).unwrap().as_str(),
        hash(&key, a).as_str()
    );
    assert_eq!(format!("{key:?}"), "OrgKey(..)");
}

#[test]
fn the_machine_token_and_device_code_never_show_in_debug_output() {
    let token = "t".repeat(40);
    let code = "d".repeat(20);
    let enrolled: crate::enrol::EnrolPollResult = serde_json::from_value(json!({
        "v": "1.0",
        "status": { "enrolled": {
            "org": "acme", "machine": "m1", "token": token, "api": "https://api.example"
        } }
    }))
    .unwrap();
    let started: crate::enrol::EnrolStarted = serde_json::from_value(json!({
        "v": "1.0", "device_code": code, "user_code": "WDJB-MJHT",
        "verification_uri": "https://app.example/device", "expires_in": 900, "interval": 5
    }))
    .unwrap();
    let shown = format!("{enrolled:?} {started:?}");
    assert!(!shown.contains(&token) && !shown.contains(&code), "{shown}");
    assert!(shown.contains("MachineToken(..)") && shown.contains("DeviceCode(..)"));
}

#[test]
fn the_computer_name_is_lower_cased_and_shaped() {
    use crate::ids::MachineName;
    assert_eq!(
        MachineName::new("Build-07.Local").unwrap().as_str(),
        "build-07.local"
    );
    for bad in ["", "my mac", "a/b", "a_b", "é", PATH, &"a".repeat(64)] {
        let shown = format!("{:?}", MachineName::new(bad));
        assert!(shown.contains("Err"), "{bad:?} accepted");
        assert!(
            bad.len() < 3 || !shown.contains(bad),
            "the error repeats {bad:?}"
        );
    }
    let start: crate::enrol::EnrolStart = serde_json::from_value(json!({
        "v": "1.0", "org": "acme", "openmoat_version": "0.32.0", "os": "linux", "arch": "x86_64"
    }))
    .unwrap();
    assert_eq!(start.hostname, None, "the field is optional");
    let written = serde_json::to_value(&start).unwrap();
    assert!(written.get("hostname").is_none(), "no name, no field");
    let upper = json!({
        "v": "1.0", "org": "acme", "openmoat_version": "0.32.0", "os": "linux",
        "arch": "x86_64", "hostname": "Build-07"
    });
    assert!(
        serde_json::from_value::<crate::enrol::EnrolStart>(upper).is_err(),
        "a receiver takes only the lower-cased form"
    );
}

/// The pairing code (ADR-163): optional, absent when there is none, of its
/// shape only, and never in `Debug` output.
#[test]
fn the_pairing_code_is_optional_shaped_and_never_shown() {
    use crate::enrol::{EnrolStart, PairCode};
    let base = json!({
        "v": "1.1", "org": "acme", "openmoat_version": "0.33.0", "os": "macos",
        "arch": "aarch64"
    });
    let start: EnrolStart = serde_json::from_value(base.clone()).unwrap();
    assert_eq!(start.pair_code, None, "the field is optional");
    let written = serde_json::to_value(&start).unwrap();
    assert!(written.get("pair_code").is_none(), "no code, no field");

    let mut paired = base.clone();
    paired["pair_code"] = json!("7KQM-4TXD");
    let start: EnrolStart = serde_json::from_value(paired).unwrap();
    assert_eq!(start.pair_code.as_ref().unwrap().as_str(), "7KQM-4TXD");
    let shown = format!("{start:?}");
    assert!(!shown.contains("7KQM"), "{shown}");
    assert!(shown.contains("PairCode(..)"), "{shown}");
    assert_eq!(
        PairCode::new("7KQM-4TXD").unwrap(),
        start.pair_code.unwrap()
    );

    for bad in [
        "",
        "7kqm-4txd",
        "7KQ",
        "7KQM 4TXD",
        "7KQM_4TXD",
        &"A".repeat(17),
    ] {
        assert!(PairCode::new(bad).is_err(), "{bad:?} accepted");
        let mut message = base.clone();
        message["pair_code"] = json!(bad);
        assert!(
            serde_json::from_value::<EnrolStart>(message).is_err(),
            "{bad:?} read"
        );
    }
}

#[test]
fn the_computer_name_is_carried_by_the_enrolment_start_alone() {
    for (name, schema) in crate::schema::messages() {
        let text = serde_json::to_string(&schema.to_value()).unwrap();
        let carries = text.contains("MachineName") || text.contains("\"hostname\"");
        assert_eq!(carries, name == "enrol-start", "{name}");
    }
}

#[test]
fn full_text_is_masked_and_keeps_the_rest() {
    let json = serde_json::to_string(&samples::full_batch()).unwrap();
    assert!(!json.contains(&secret()), "{json}");
    assert!(json.contains("[redacted]"));
    assert!(json.contains(PATH), "full text keeps the paths");
    assert!(json.contains(HOST), "full text keeps the hosts");
    assert!(
        !json.contains(SESSION),
        "the session id is hashed in both forms"
    );
}

#[test]
fn shown_text_says_when_masking_hid_part_of_it() {
    let shown = ShownText::masked(&Masker, &format!("echo {}", secret()), false);
    assert_eq!(shown.text(), "echo [redacted]");
    assert!(shown.redacted());
    assert!(!ShownText::masked(&Masker, "ls", true).redacted());
    let request = samples::approval_request(true);
    assert!(request.text.as_ref().is_some_and(ShownText::redacted));
}

#[test]
fn an_answer_is_bound_to_the_request_and_its_digest() {
    let request = samples::approval_request(false);
    let answer = ApprovalAnswer {
        v: CURRENT,
        id: request.id.clone(),
        digest: request.digest.clone(),
        verdict: Verdict::Approve,
        approver: ApproverId::new("cloud:u_12ab").unwrap(),
        answered_ms: request.created_ms + 1_000,
    };
    assert!(answer.answers(&request));
    let mut other = samples::approval_request(false);
    other.digest = crate::ids::CallDigest::new(&"ef".repeat(32)).unwrap();
    assert!(!answer.answers(&other), "another call under the same id");
    assert!(answer.clone().for_request(&other).is_err());
    other = samples::approval_request(false);
    other.id = crate::ids::RequestId::new(&"01".repeat(16)).unwrap();
    assert!(!answer.answers(&other), "another request for the same call");
    assert_eq!(Verdict::Approve.word(), "approved");
    assert_eq!(Verdict::Deny.word(), "denied");
}
