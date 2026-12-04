//! What `openmoat cloud enrol` reads from Cloud during the device-code
//! sign-in, and the Cloud sink's `share:` list (ADR-152, ADR-153). The first
//! byte picks one, the rest is the input:
//!
//! - Cloud's answers to the sign-in's start and polls, read version first
//!   (`openmoat_protocol::read_message`), must report errors and never panic;
//!   what reads writes back and reads again as the same value;
//! - a `share:` list (comma-separated names, `share_names` from the first
//!   byte's low bit) must parse or be refused without panicking; a list
//!   that parses names only known groups, names each once and turns names
//!   on only beside `identities`; and the v1.1 example batch limited to it
//!   keeps each addition only when its group is on.

#![no_main]

use libfuzzer_sys::fuzz_target;
use openmoat_protocol::decision::{DecisionBatch, Events};
use openmoat_protocol::enrol::{EnrolPollResult, EnrolStarted};
use openmoat_protocol::{Group, Limit as _, Share, read_message};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Every addition v1.1 makes to a batch, filled in.
const FULL: &str = include_str!("../../spec/protocol/v1/examples/decision-batch.v1-1.json");

fn round_trip<T: DeserializeOwned + Serialize + PartialEq + std::fmt::Debug>(bytes: &[u8]) {
    let Ok(message) = read_message::<T>(bytes) else {
        return;
    };
    let written = serde_json::to_vec(&message).expect("a message that reads writes");
    let again: T = read_message(&written).expect("what was written reads");
    assert_eq!(again, message);
}

fn share(names: bool, text: &str) {
    let list: Vec<&str> = if text.is_empty() {
        Vec::new()
    } else {
        text.split(',').collect()
    };
    let Ok(share) = Share::parse(list.iter().copied(), names) else {
        return;
    };
    let on: Vec<Group> = share.groups().collect();
    assert_eq!(on.len(), list.len(), "each group once");
    for name in &list {
        assert!(Group::ALL.iter().any(|g| g.name() == *name), "{name:?}");
    }
    assert!(share.names().is_none() || share.has(Group::Identities));
    let mut batch: DecisionBatch = serde_json::from_str(FULL).expect("the example reads");
    batch.limit(&share);
    let Events::MetadataOnly(events) = &batch.events else {
        panic!("the example is metadata only");
    };
    for event in events {
        assert!(share.has(Group::Taint) || event.taint.is_empty());
        assert!(share.has(Group::Team) || event.shadow.is_empty());
        assert!(share.has(Group::Identities) || event.call.repository.is_none());
        assert!(share.has(Group::Identities) || event.call.mcp_server.is_none());
        assert!(share.names().is_some() || event.call.names.is_none());
    }
    assert!(share.has(Group::Sessions) || batch.sessions.is_empty());
    assert!(share.has(Group::Usage) || batch.usage.is_empty());
}

fuzz_target!(|data: &[u8]| {
    let Some((&pick, bytes)) = data.split_first() else {
        return;
    };
    match pick % 3 {
        0 => round_trip::<EnrolStarted>(bytes),
        1 => round_trip::<EnrolPollResult>(bytes),
        _ => {
            if let Ok(text) = std::str::from_utf8(bytes) {
                share(pick & 0x80 != 0, text);
            }
        }
    }
});
