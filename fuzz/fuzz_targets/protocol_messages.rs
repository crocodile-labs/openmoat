//! What a machine reads from OpenMoat Cloud (ADR-152), and the metadata it
//! sends. The first byte picks one of the messages a machine receives, the
//! rest is the message:
//!
//! - reading it, version first, must report errors and never panic;
//! - a message that reads must write back and read again as the same value;
//! - a metadata-only event built from fuzzed text (a session id, a command
//!   line, a rule id) must hold no string but its fixed agent id, a verdict,
//!   a tool kind, its event id, the rule id when that has the shape of one,
//!   and 64-digit keyed hashes.

#![no_main]

use libfuzzer_sys::fuzz_target;
use openmoat_core::{Action, Decision, Verdict};
use openmoat_hosts::Host;
use openmoat_protocol::approval::ApprovalAnswer;
use openmoat_protocol::decision::{CallMetadata, MetadataEvent};
use openmoat_protocol::enrol::{EnrolPollResult, EnrolStarted};
use openmoat_protocol::ids::{AgentId, EventId};
use openmoat_protocol::team::TeamBundleDescriptor;
use openmoat_protocol::witness::{WitnessRequest, WitnessResponse};
use openmoat_protocol::{OrgKey, Version};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// `bytes` read as `T` after its version; when it reads, it writes back and
/// reads again as the same value.
fn round_trip<T: DeserializeOwned + Serialize + PartialEq + std::fmt::Debug>(bytes: &[u8]) {
    if Version::check_message(bytes).is_err() {
        return;
    }
    let Ok(message) = serde_json::from_slice::<T>(bytes) else {
        return;
    };
    let written = serde_json::to_vec(&message).expect("a message that reads writes");
    let again: T = serde_json::from_slice(&written).expect("what was written reads");
    assert_eq!(again, message);
}

/// Every string in `value`, keys left out.
fn strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.push(s.clone()),
        Value::Array(items) => items.iter().for_each(|v| strings(v, out)),
        Value::Object(map) => map.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

fn metadata_only(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    // The first half is the session id, the rest the command and rule id.
    let middle = text
        .char_indices()
        .nth(text.chars().count() / 2)
        .map_or(text.len(), |(i, _)| i);
    let (session, rest) = text.split_at(middle);
    let agent = AgentId::known(Host::ALL[0].id()).expect("a host id is an agent id");
    let key = OrgKey::new(&[3; OrgKey::LEN]);
    let action = Action::Shell {
        command: rest.to_owned(),
    };
    let call = CallMetadata::of(&key, agent.clone(), session, Some(&action)).expect("hashing");
    let decision = Decision::single(Verdict::Deny, rest, session.to_owned());
    let id = EventId::new(1).expect("an event id");
    // A rule id of the wrong shape is refused, never carried.
    let Ok(event) = MetadataEvent::of(id, 0, call, &decision) else {
        return;
    };
    let json = serde_json::to_value(&event).expect("an event writes");
    let mut found = Vec::new();
    strings(&json, &mut found);
    for s in found {
        let hash = s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        let fixed = [agent.as_str(), "deny", "shell", "1"].contains(&s.as_str());
        let rule = s == rest && openmoat_protocol::ids::RuleId::new(rest).is_ok();
        assert!(
            hash || fixed || rule,
            "free text in a metadata event: {s:?}"
        );
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&pick, bytes)) = data.split_first() else {
        return;
    };
    match pick % 6 {
        0 => round_trip::<ApprovalAnswer>(bytes),
        1 => round_trip::<TeamBundleDescriptor>(bytes),
        2 => round_trip::<EnrolStarted>(bytes),
        3 => round_trip::<EnrolPollResult>(bytes),
        4 => {
            let Ok(text) = std::str::from_utf8(bytes) else {
                return;
            };
            if let Ok(response) = WitnessResponse::parse(text) {
                assert_eq!(WitnessResponse::parse(&response.body()), Ok(response));
            }
            if let Ok(request) = WitnessRequest::parse(text) {
                assert_eq!(WitnessRequest::parse(&request.body()), Ok(request));
            }
        }
        _ => metadata_only(bytes),
    }
});
