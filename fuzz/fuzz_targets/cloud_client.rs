//! What `openmoat cloud enrol` reads from Cloud during the device-code
//! sign-in, and the Cloud sink's `share:` list (ADR-152, ADR-153). The first
//! byte picks one, the rest is the input:
//!
//! - Cloud's answers to the sign-in's start and polls, read version first
//!   (`openmoat_protocol::read_message`), must report errors and never panic;
//!   what reads writes back and reads again as the same value; a page address
//!   that reads is `https://`, or plain `http://` to this machine only;
//! - what a Cloud reads from a machine (picks 3, 4 and 5: the sign-in's start
//!   and poll, and `machine-leave`), the same way: a Cloud server decodes
//!   them with this crate; a start's pairing code that reads has its shape
//!   and never shows in `Debug` output;
//! - a `share:` list (comma-separated names, `share_names` from the first
//!   byte's high bit) must parse or be refused without panicking; a list
//!   that parses names only known groups, names each once and turns names
//!   on only beside `identities`; and the v1.1 example batch limited to it
//!   keeps each addition only when its group is on.

#![no_main]

use libfuzzer_sys::fuzz_target;
use openmoat_protocol::decision::{DecisionBatch, Events};
use openmoat_protocol::enrol::{EnrolPoll, EnrolPollResult, EnrolStart, EnrolStarted, PairCode};
use openmoat_protocol::report::MachineLeave;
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

/// A pairing code that reads has its shape, reads again through
/// `PairCode::new`, and never shows in `Debug` output.
fn pair_code(start: &EnrolStart) {
    let Some(code) = &start.pair_code else {
        return;
    };
    let text = code.as_str();
    assert!((4..=16).contains(&text.len()), "{text:?}");
    assert!(
        text.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'),
        "{text:?}"
    );
    assert_eq!(PairCode::new(text).ok().as_ref(), Some(code));
    assert!(!format!("{start:?}").contains(text), "{text:?} shown");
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
    match pick & 0x7f {
        0 => {
            round_trip::<EnrolStarted>(bytes);
            if let Ok(started) = read_message::<EnrolStarted>(bytes) {
                let page = started.verification_uri.as_str();
                let local = ["http://localhost", "http://127.0.0.1", "http://[::1]"]
                    .iter()
                    .any(|host| page.starts_with(host));
                assert!(page.starts_with("https://") || local, "{page:?}");
                assert_eq!(started.verification_uri.is_loopback_http(), local);
            }
        }
        1 => round_trip::<EnrolPollResult>(bytes),
        3 => {
            round_trip::<EnrolStart>(bytes);
            if let Ok(start) = read_message::<EnrolStart>(bytes) {
                pair_code(&start);
            }
        }
        4 => round_trip::<EnrolPoll>(bytes),
        5 => round_trip::<MachineLeave>(bytes),
        _ => {
            if let Ok(text) = std::str::from_utf8(bytes) {
                share(pick & 0x80 != 0, text);
            }
        }
    }
});
