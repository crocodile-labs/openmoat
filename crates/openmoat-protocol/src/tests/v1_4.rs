//! Protocol v1.4 (ADR-179): the audit log's checkpoint verifier key in the
//! inventory. It is a public key whose name and key id are the ones its key
//! gives; a 1.4 sender writes an older receiver none of it; and it belongs
//! to no group of `share:`.

use serde_json::Value;

use super::samples::VERIFIER_KEY;
use super::schemas::schema;
use super::validator::Validator;
use crate::inventory::InventorySnapshot;
use crate::share::{Group, Limit, Message, Share};
use crate::version::{CURRENT, Refusal, V1_0, V1_1, V1_2, V1_3, V1_4};
use crate::witness::AuditVerifierKey;
use crate::{ProtocolError, read_message};

fn example(name: &str) -> InventorySnapshot {
    let bytes = std::fs::read(super::spec_dir().join("examples").join(name)).unwrap();
    read_message(&bytes).unwrap()
}

fn snapshot_1_4() -> InventorySnapshot {
    example("inventory-snapshot.v1-4.json")
}

/// The keys of the snapshot's `audit` object, as it is written.
fn audit_keys(snapshot: &InventorySnapshot) -> Vec<String> {
    let value = serde_json::to_value(snapshot).unwrap();
    value["audit"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

fn read(text: &str) -> Result<AuditVerifierKey, serde_json::Error> {
    serde_json::from_value(Value::String(text.to_owned()))
}

#[test]
fn a_1_4_inventory_carries_the_verifier_key_fits_its_schema_and_round_trips() {
    let snapshot = snapshot_1_4();
    assert_eq!(snapshot.v, V1_4);
    assert_eq!(CURRENT, V1_4);
    let key = snapshot.audit.verifier_key.as_ref().unwrap();
    assert_eq!(key.as_str(), VERIFIER_KEY);
    assert_eq!(key.origin(), "openmoat.dev/audit/21fe31dfa154a261");
    let value = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(value["audit"]["verifier_key"], VERIFIER_KEY);
    let errors = Validator::new(&schema("inventory-snapshot")).validate(&value);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let back: InventorySnapshot = serde_json::from_value(value).unwrap();
    assert_eq!(back, snapshot);
    snapshot.encode().unwrap();
}

#[test]
fn a_1_4_inventory_written_for_an_older_receiver_has_no_verifier_key() {
    for receiver in [V1_3, V1_2, V1_1, V1_0] {
        let written = snapshot_1_4().written_for(receiver).unwrap();
        assert_eq!(written.v, receiver);
        assert_eq!(written.audit.verifier_key, None);
        let keys = audit_keys(&written);
        assert!(
            !keys.iter().any(|k| k == "verifier_key"),
            "sent to {receiver}"
        );
        let json = String::from_utf8(written.encode().unwrap()).unwrap();
        assert!(!json.contains("openmoat.dev/audit/"), "{receiver}: {json}");
        // What the receiver's own version defines stays.
        assert_eq!(written.audit.checkpoint_size, Some(18_000));
    }
    // A 1.3 receiver still gets 1.3's agent fields.
    let at_1_3 = snapshot_1_4().written_for(V1_3).unwrap();
    assert!(at_1_3.agents[0].hook.is_some());
    // A 1.4 receiver gets it all.
    assert_eq!(snapshot_1_4().written_for(V1_4).unwrap(), snapshot_1_4());
}

#[test]
fn a_1_3_receiver_refuses_a_1_4_message_by_its_version() {
    assert_eq!(V1_3.accepts(V1_4), Err(Refusal::TooNew));
    let json = snapshot_1_4().encode().unwrap();
    assert_eq!(crate::Version::of_message(&json).unwrap(), V1_4);
}

#[test]
fn the_verifier_key_belongs_to_no_group() {
    let mut none = snapshot_1_4();
    none.limit(&Share::none());
    assert!(none.audit.verifier_key.is_some());
    for group in Group::ALL {
        let mut only = snapshot_1_4();
        only.limit(&Share::parse(vec![group.name()], false).unwrap());
        assert!(only.audit.verifier_key.is_some(), "{}", group.name());
    }
}

#[test]
fn a_verifier_key_is_one_whose_name_and_key_id_its_key_gives() {
    assert_eq!(
        AuditVerifierKey::new(VERIFIER_KEY).unwrap().as_str(),
        VERIFIER_KEY
    );
    assert_eq!(read(VERIFIER_KEY).unwrap().to_string(), VERIFIER_KEY);
    // Each of these has the schema's shape, and names a key or a key id its
    // key does not give: another log's name over this key, or the reverse.
    let pattern = regex::Regex::new(AuditVerifierKey::PATTERN).unwrap();
    for wrong in [
        VERIFIER_KEY.replacen("21fe31dfa154a261", "21fe31dfa154a262", 1),
        VERIFIER_KEY.replacen("+3024c699+", "+3024c698+", 1),
        VERIFIER_KEY.replacen("B1Ea", "B1Eb", 1),
        VERIFIER_KEY.replacen("+AddamAG", "+AedamAG", 1),
    ] {
        assert!(pattern.is_match(&wrong), "{wrong}");
        assert!(AuditVerifierKey::new(&wrong).is_err(), "takes `{wrong}`");
        assert!(read(&wrong).is_err(), "reads `{wrong}`");
    }
    let seed = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";
    let witness_type = VERIFIER_KEY.replacen("+AddamAG", "+BNdamAG", 1);
    for bad in [
        // A private key, in the signing key file's form or alone.
        seed.to_owned(),
        format!("openmoat-audit-signing-v1\n{seed}\n"),
        format!("openmoat.dev/audit/21fe31dfa154a261+3024c699+{seed}"),
        // A witness's key (type 0x04), and another log's name.
        witness_type,
        VERIFIER_KEY.replacen("openmoat.dev/audit/", "sum.golang.org/", 1),
        // Padding, spaces, another length.
        format!("{VERIFIER_KEY}="),
        format!("{VERIFIER_KEY}\n"),
        format!(" {VERIFIER_KEY}"),
        VERIFIER_KEY[..VERIFIER_KEY.len() - 4].to_owned(),
        String::new(),
    ] {
        assert!(
            matches!(
                AuditVerifierKey::new(&bad),
                Err(ProtocolError::Invalid { .. })
            ),
            "takes `{bad}`"
        );
        assert!(read(&bad).is_err(), "reads `{bad}`");
    }
}

#[test]
fn the_1_3_inventory_still_reads_as_1_4_without_a_key() {
    let bytes =
        std::fs::read(super::spec_dir().join("../compat/v1.3/inventory-snapshot.v1-3.json"))
            .unwrap();
    let old: InventorySnapshot = read_message(&bytes).unwrap();
    assert_eq!(old.v, V1_3);
    assert_eq!(old.audit.verifier_key, None);
    assert!(!audit_keys(&old).iter().any(|k| k == "verifier_key"));
    // The v1.3 example in `examples/` is the same snapshot.
    assert_eq!(example("inventory-snapshot.v1-3.json"), old);
}

#[test]
fn an_audit_state_refuses_a_field_it_does_not_define() {
    let mut value = serde_json::to_value(snapshot_1_4()).unwrap();
    value["audit"]["signing_key"] = Value::from("openmoat-audit-signing-v1");
    assert!(serde_json::from_value::<InventorySnapshot>(value).is_err());
}
