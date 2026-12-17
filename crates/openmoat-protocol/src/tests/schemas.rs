//! The committed schemas under `spec/protocol/v1/` are exactly what the
//! types generate (`OPENMOAT_TEST_UPDATE_SCHEMAS=1` rewrites them; review the
//! diff), use only keywords the validator implements, and accept the
//! messages the client builds.

use std::fs;

use serde_json::{Value, json};

use super::samples;
use super::validator::{Validator, unknown_keywords};
use crate::schema::messages;

fn committed(name: &str) -> String {
    fs::read_to_string(super::spec_dir().join(format!("{name}.schema.json"))).unwrap_or_default()
}

pub fn schema(name: &str) -> Value {
    let (_, schema) = messages().into_iter().find(|(n, _)| *n == name).unwrap();
    schema.to_value()
}

#[test]
fn the_committed_schemas_are_the_generated_ones() {
    let update = std::env::var_os("OPENMOAT_TEST_UPDATE_SCHEMAS").is_some();
    let mut stale = Vec::new();
    for (name, schema) in messages() {
        let text = format!("{}\n", serde_json::to_string_pretty(&schema).unwrap());
        if committed(name) != text {
            if update {
                let path = super::spec_dir().join(format!("{name}.schema.json"));
                fs::write(path, &text).unwrap();
            } else {
                stale.push(name);
            }
        }
    }
    assert!(
        stale.is_empty(),
        "schemas differ from the types: {stale:?}; run \
         OPENMOAT_TEST_UPDATE_SCHEMAS=1 cargo test -p openmoat-protocol and review the diff"
    );
    let mut files: Vec<String> = fs::read_dir(super::spec_dir())
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter(|n| n.ends_with(".schema.json"))
        .collect();
    files.sort();
    let mut expected: Vec<String> = messages()
        .iter()
        .map(|(n, _)| format!("{n}.schema.json"))
        .collect();
    expected.sort();
    assert_eq!(
        files, expected,
        "a schema file without a message, or the reverse"
    );
}

#[test]
fn the_schemas_use_only_keywords_the_validator_implements() {
    let mut unknown = Vec::new();
    for (name, schema) in messages() {
        let value = schema.to_value();
        assert_eq!(
            value["$schema"], "https://json-schema.org/draft/2020-12/schema",
            "{name}"
        );
        unknown_keywords(&value, name, &mut unknown);
    }
    assert!(unknown.is_empty(), "{}", unknown.join("\n"));
}

#[test]
fn the_messages_the_client_builds_fit_their_schemas() {
    let built = [
        (
            "decision-batch",
            serde_json::to_value(samples::metadata_batch()),
        ),
        (
            "decision-batch",
            serde_json::to_value(samples::full_batch()),
        ),
        (
            "decision-batch",
            serde_json::to_value(super::v1_2::batch_1_2()),
        ),
        (
            "approval-request",
            serde_json::to_value(samples::approval_request(false)),
        ),
        (
            "approval-request",
            serde_json::to_value(samples::approval_request(true)),
        ),
    ];
    for (name, value) in built {
        let schema = schema(name);
        let errors = Validator::new(&schema).validate(&value.unwrap());
        assert!(errors.is_empty(), "{name}: {}", errors.join("\n"));
    }
}

#[test]
fn the_schemas_refuse_what_the_types_refuse() {
    let batch = serde_json::to_value(samples::metadata_batch()).unwrap();
    let schema = schema("decision-batch");
    let validator = Validator::new(&schema);
    let edits: [(&str, Value); 6] = [
        ("/events/metadata_only/0/command_text", json!("rm -rf /")),
        ("/events/metadata_only/0/call/agent", json!("/bin/sh")),
        ("/events/metadata_only/0/call/command", json!("rm -rf /")),
        ("/events/metadata_only/0/verdict", json!("maybe")),
        ("/v", json!("1")),
        ("/events/full_text", json!([])),
    ];
    for (pointer, value) in edits {
        let mut bad = batch.clone();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        bad.pointer_mut(parent).unwrap()[key] = value;
        assert!(
            !validator.validate(&bad).is_empty(),
            "the schema accepts {pointer}"
        );
        assert!(
            serde_json::from_value::<crate::decision::DecisionBatch>(bad).is_err(),
            "the type accepts {pointer}"
        );
    }
}
