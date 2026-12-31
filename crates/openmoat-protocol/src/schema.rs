//! The JSON Schema of every JSON message, generated from its Rust type
//! (ADR-152 decision 2). The committed copies are `spec/protocol/v1/<name>.schema.json`;
//! the crate's tests fail when they differ from what this module generates.
//!
//! The witness request and answer are C2SP text, not JSON, and have none.

use schemars::{JsonSchema, Schema, SchemaGenerator};

use crate::approval::{ApprovalAnswer, ApprovalAnswers, ApprovalRequest};
use crate::decision::DecisionBatch;
use crate::discovery::Discovery;
use crate::enrol::{EnrolPoll, EnrolPollResult, EnrolStart, EnrolStarted};
use crate::inventory::InventorySnapshot;
use crate::report::{CheckDiffReport, MachineLeave, TeamApplyReport};
use crate::team::TeamBundleDescriptor;

/// Every JSON message: its name (the schema's file name without
/// `.schema.json`, and an example's name before its first `.`) and its schema.
#[must_use]
pub fn messages() -> Vec<(&'static str, Schema)> {
    vec![
        ("decision-batch", of::<DecisionBatch>()),
        ("inventory-snapshot", of::<InventorySnapshot>()),
        ("enrol-start", of::<EnrolStart>()),
        ("enrol-started", of::<EnrolStarted>()),
        ("enrol-poll", of::<EnrolPoll>()),
        ("enrol-poll-result", of::<EnrolPollResult>()),
        ("approval-request", of::<ApprovalRequest>()),
        ("approval-answer", of::<ApprovalAnswer>()),
        ("approval-answers", of::<ApprovalAnswers>()),
        ("team-bundle-descriptor", of::<TeamBundleDescriptor>()),
        ("team-apply-report", of::<TeamApplyReport>()),
        ("check-diff-report", of::<CheckDiffReport>()),
        ("machine-leave", of::<MachineLeave>()),
        ("discovery", of::<Discovery>()),
    ]
}

/// `T`'s schema, draft 2020-12, its parts under `$defs`.
fn of<T: JsonSchema>() -> Schema {
    SchemaGenerator::default().into_root_schema_for::<T>()
}
