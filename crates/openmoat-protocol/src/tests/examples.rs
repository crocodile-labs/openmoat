//! The golden examples under `spec/protocol/v1/examples/`: each JSON one
//! fits its message's schema, reads into its type, writes back to the same
//! JSON, and carries a version this build reads. Every message has one.

use std::collections::BTreeSet;
use std::fs;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::schemas::schema;
use super::validator::Validator;
use crate::approval::{ApprovalAnswer, ApprovalAnswers, ApprovalRequest};
use crate::decision::DecisionBatch;
use crate::discovery::Discovery;
use crate::enrol::{EnrolPoll, EnrolPollResult, EnrolStart, EnrolStarted};
use crate::inventory::InventorySnapshot;
use crate::report::{CheckDiffReport, MachineLeave, TeamApplyReport};
use crate::schema::messages;
use crate::team::TeamBundleDescriptor;
use crate::version::Version;

/// `value` read as `T` and written back.
fn round_trip<T: DeserializeOwned + Serialize>(value: &Value) -> Result<Value, String> {
    let typed: T = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    serde_json::to_value(typed).map_err(|e| e.to_string())
}

/// `value` read as the message `name` and written back.
pub(super) fn through_type(name: &str, value: &Value) -> Result<Value, String> {
    match name {
        "decision-batch" => round_trip::<DecisionBatch>(value),
        "inventory-snapshot" => round_trip::<InventorySnapshot>(value),
        "enrol-start" => round_trip::<EnrolStart>(value),
        "enrol-started" => round_trip::<EnrolStarted>(value),
        "enrol-poll" => round_trip::<EnrolPoll>(value),
        "enrol-poll-result" => round_trip::<EnrolPollResult>(value),
        "approval-request" => round_trip::<ApprovalRequest>(value),
        "approval-answer" => round_trip::<ApprovalAnswer>(value),
        "approval-answers" => round_trip::<ApprovalAnswers>(value),
        "team-bundle-descriptor" => round_trip::<TeamBundleDescriptor>(value),
        "team-apply-report" => round_trip::<TeamApplyReport>(value),
        "check-diff-report" => round_trip::<CheckDiffReport>(value),
        "machine-leave" => round_trip::<MachineLeave>(value),
        "discovery" => round_trip::<Discovery>(value),
        other => Err(format!("no message is named `{other}`")),
    }
}

#[test]
fn every_example_fits_its_schema_and_round_trips() {
    let dir = super::spec_dir().join("examples");
    let mut seen = BTreeSet::new();
    let mut failures = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let name = file.split('.').next().unwrap().to_owned();
        let bytes = fs::read(&path).unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        // The discovery document has its own whole-number version instead of `v`.
        let version = if name == "discovery" {
            Discovery::read(&bytes).map(|_| ())
        } else {
            Version::check_message(&bytes).map(|_| ())
        };
        if let Err(e) = version {
            failures.push(format!("{file}: {e}"));
        }
        let schema = schema(&name);
        for error in Validator::new(&schema).validate(&value) {
            failures.push(format!("{file}: {error}"));
        }
        match through_type(&name, &value) {
            Ok(back) if back == value => {}
            Ok(back) => failures.push(format!("{file}: writes back as {back}")),
            Err(e) => failures.push(format!("{file}: {e}")),
        }
        seen.insert(name);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let all: BTreeSet<String> = messages().iter().map(|(n, _)| (*n).to_owned()).collect();
    assert_eq!(seen, all, "every message has an example");
}
