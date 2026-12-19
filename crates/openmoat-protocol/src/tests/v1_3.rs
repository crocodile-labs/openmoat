//! Protocol v1.3 (ADR-172): each agent's hook state, trust, liveness,
//! Hosted MCP entry and config files in the inventory. A file is named by
//! its host spec's base name, never a path; its digest is keyed and needs
//! `identities`; a 1.3 sender writes an older receiver none of it; and a
//! snapshot is bounded in agents, files and bytes.

use serde_json::Value;

use super::samples;
use super::schemas::schema;
use super::validator::Validator;
use crate::ids::SpecFileName;
use crate::inventory::{
    ConfigFile, ConfigKind, ConfigScope, InventorySnapshot, MAX_AGENTS, MAX_BYTES,
    MAX_CONFIGS_PER_AGENT, ManagedBy, ParseState, PinState,
};
use crate::keyed::{ConfigDigest, McpServerHash, OrgKey};
use crate::share::{Group, Limit, Message, Share};
use crate::version::{CURRENT, Refusal, V1_0, V1_1, V1_2, V1_3};
use crate::{ProtocolError, read_message};

/// The fields v1.3 added to each agent.
const ADDED: [&str; 7] = [
    "hook",
    "hook_trust",
    "liveness",
    "hosted_mcp",
    "mcp_pinned",
    "foreign_hooks",
    "configs",
];

fn example(name: &str) -> InventorySnapshot {
    let bytes = std::fs::read(super::spec_dir().join("examples").join(name)).unwrap();
    read_message(&bytes).unwrap()
}

/// The v1.3 example, with every agent field and a digest on every file.
fn snapshot_1_3() -> InventorySnapshot {
    let mut snapshot = example("inventory-snapshot.v1-3.json");
    snapshot.agents[0].foreign_hooks = Some(1);
    for file in snapshot.agents.iter_mut().flat_map(|a| &mut a.configs) {
        file.digest = Some(ConfigDigest::of(&samples::key(), b"{\"hooks\":{}}").unwrap());
    }
    snapshot
}

fn file(name: &'static str) -> ConfigFile {
    ConfigFile {
        kind: ConfigKind::HookConfig,
        scope: ConfigScope::User,
        file: SpecFileName::known(name).unwrap(),
        moved: false,
        exists: true,
        parse: ParseState::Ok,
        mcp_servers: Some(2),
        openmoat_entry: true,
        managed_by: ManagedBy::Openmoat,
        pin: PinState::Pinned,
        modified_ms: Some(ConfigFile::minute(1_764_633_612_345)),
        digest: Some(ConfigDigest::of(&samples::key(), b"{}").unwrap()),
    }
}

fn agent_keys(snapshot: &InventorySnapshot) -> Vec<String> {
    let value = serde_json::to_value(snapshot).unwrap();
    value["agents"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|a| a.as_object().unwrap().keys().cloned())
        .collect()
}

fn with_groups(groups: &[Group]) -> InventorySnapshot {
    let mut snapshot = snapshot_1_3();
    let names: Vec<&str> = groups.iter().map(|g| g.name()).collect();
    snapshot.limit(&Share::parse(names, false).unwrap());
    snapshot
}

fn digests(snapshot: &InventorySnapshot) -> usize {
    snapshot
        .agents
        .iter()
        .flat_map(|a| &a.configs)
        .filter(|f| f.digest.is_some())
        .count()
}

#[test]
fn a_full_1_3_inventory_fits_its_schema_and_round_trips() {
    let snapshot = snapshot_1_3();
    let value = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(value["v"], "1.3");
    let errors = Validator::new(&schema("inventory-snapshot")).validate(&value);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let back: InventorySnapshot = serde_json::from_value(value).unwrap();
    assert_eq!(back, snapshot);
    let keys = agent_keys(&snapshot);
    for key in ADDED {
        assert!(keys.iter().any(|k| k == key), "`{key}` missing");
    }
    let json = snapshot.encode().unwrap();
    assert!(
        json.len() < MAX_BYTES / 4,
        "six agents take {} bytes",
        json.len()
    );
    assert_eq!(CURRENT, V1_3);
}

#[test]
fn a_1_3_inventory_written_for_1_2_has_none_of_the_additions() {
    for receiver in [V1_2, V1_1, V1_0] {
        let written = snapshot_1_3().written_for(receiver).unwrap();
        assert_eq!(written.v, receiver);
        let keys = agent_keys(&written);
        for key in ADDED {
            assert!(!keys.iter().any(|k| k == key), "`{key}` sent to {receiver}");
        }
        // What the receiver's own version defines stays.
        assert_eq!(written.agents.len(), 6);
        assert!(written.agents.iter().all(|a| a.hook_installed));
    }
    // A 1.3 receiver gets it all.
    assert_eq!(snapshot_1_3().written_for(V1_3).unwrap(), snapshot_1_3());
}

#[test]
fn a_1_2_receiver_refuses_a_1_3_message_by_its_version() {
    // The receiver's contract: a newer minor is refused from `v`, before
    // the body, so a 1.2 Cloud never half-reads a 1.3 snapshot.
    assert_eq!(V1_2.accepts(V1_3), Err(Refusal::TooNew));
    let json = snapshot_1_3().encode().unwrap();
    assert_eq!(
        crate::Version::of_message(&json).unwrap(),
        V1_3,
        "the version is read alone"
    );
}

#[test]
fn config_digests_need_the_identities_group() {
    let none = with_groups(&[]);
    assert_eq!(digests(&none), 0);
    let json = serde_json::to_string(&none).unwrap();
    assert!(!json.contains("\"digest\""), "{json}");
    // The rest of each file stays: only the digest is the group's.
    assert_eq!(none.agents[0].configs.len(), 2);
    assert!(none.agents[0].configs[0].modified_ms.is_some());
    for group in Group::ALL {
        let only = with_groups(&[group]);
        let expected = if group == Group::Identities {
            digests(&snapshot_1_3())
        } else {
            0
        };
        assert_eq!(digests(&only), expected, "{}", group.name());
    }
    // A 1.0 receiver gets none either, as metadata only.
    assert_eq!(digests(&snapshot_1_3().written_for(V1_0).unwrap()), 0);
}

#[test]
fn a_spec_file_name_takes_no_path_or_separator() {
    for name in [
        "settings.json",
        ".claude.json",
        "config.toml",
        "mcp-config.json",
    ] {
        assert_eq!(SpecFileName::known(name).unwrap().as_str(), name);
    }
    // Two host specs name a file in a subdirectory: only the base name
    // goes, never the directory.
    for bad in [
        "hooks/openmoat.json",
        "extensions/openmoat.js",
        "/Users/alice/.claude/settings.json",
        "~/.claude/settings.json",
        "..\\settings.json",
        "a\\b",
        ".",
        "..",
        "..settings",
        "",
        "settings json",
        "settings.json\n",
    ] {
        assert!(SpecFileName::known(bad).is_err(), "takes `{bad}`");
        let read = serde_json::from_value::<SpecFileName>(Value::String(bad.to_owned()));
        assert!(read.is_err(), "reads `{bad}`");
    }
    assert!(SpecFileName::known("a".repeat(64).leak()).is_err());
    assert!(SpecFileName::known(format!(".{}", "a".repeat(63)).leak()).is_ok());
}

#[test]
fn a_config_file_takes_no_path_field_and_no_project_scope() {
    let value = serde_json::to_value(file("settings.json")).unwrap();
    assert!(serde_json::from_value::<ConfigFile>(value.clone()).is_ok());
    let mut bad = value.clone();
    bad["path"] = Value::from("/Users/alice/clients/acme/.claude/settings.json");
    assert!(serde_json::from_value::<ConfigFile>(bad).is_err());
    let mut bad = value.clone();
    bad["scope"] = Value::from("project");
    assert!(serde_json::from_value::<ConfigFile>(bad).is_err());
    let mut bad = value;
    bad["file"] = Value::from("clients/acme/settings.json");
    assert!(serde_json::from_value::<ConfigFile>(bad).is_err());
}

#[test]
fn a_config_digest_is_keyed_and_domain_separated() {
    let key = samples::key();
    let bytes = b"{\"model\":\"opus\"}";
    let digest = ConfigDigest::of(&key, bytes).unwrap();
    assert_eq!(digest.as_str().len(), 64);
    assert_eq!(digest, ConfigDigest::of(&key, bytes).unwrap());
    assert_ne!(
        digest,
        ConfigDigest::of(&key, b"{\"model\":\"haiku\"}").unwrap()
    );
    assert_ne!(
        digest,
        ConfigDigest::of(&OrgKey::new(&[8; 32]), bytes).unwrap()
    );
    let plain = crate::shaped::hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref());
    assert_ne!(digest.as_str(), plain, "not a plain SHA-256");
    let text = std::str::from_utf8(bytes).unwrap();
    assert_ne!(
        digest.as_str(),
        McpServerHash::of(&key, text).unwrap().as_str(),
        "not an MCP server hash of the same text"
    );
}

#[test]
fn an_inventory_over_the_agent_or_config_limit_is_refused() {
    let base = snapshot_1_3();
    let invalid = |s: &InventorySnapshot| {
        matches!(s.validate(), Err(ProtocolError::Invalid { .. }))
            && matches!(s.encode(), Err(ProtocolError::Invalid { .. }))
    };

    let mut agents = base.clone();
    agents.agents = vec![base.agents[0].clone(); MAX_AGENTS];
    agents.validate().unwrap();
    agents.agents.push(base.agents[0].clone());
    assert!(invalid(&agents), "{} agents", agents.agents.len());

    let mut files = base.clone();
    files.agents[0].configs = vec![file("settings.json"); MAX_CONFIGS_PER_AGENT];
    files.validate().unwrap();
    files.agents[0].configs.push(file("settings.json"));
    assert!(invalid(&files), "{} files", files.agents[0].configs.len());

    // Within both limits, but over the bytes a machine sends.
    let mut full = base.clone();
    let mut agent = base.agents[0].clone();
    agent.configs = vec![file(".claude.json"); MAX_CONFIGS_PER_AGENT];
    full.agents = vec![agent; MAX_AGENTS];
    full.validate().unwrap();
    let error = full.encode().unwrap_err().to_string();
    assert!(error.contains("64 KiB"), "{error}");
}

#[test]
fn an_edit_time_is_sent_to_the_minute() {
    assert_eq!(ConfigFile::minute(1_764_633_612_345), 1_764_633_600_000);
    assert_eq!(ConfigFile::minute(1_764_633_600_000), 1_764_633_600_000);
    assert_eq!(ConfigFile::minute(-1), -60_000);
    assert_eq!(ConfigFile::minute(i64::MIN), i64::MIN);
    let mut snapshot = snapshot_1_3();
    snapshot.validate().unwrap();
    snapshot.agents[0].configs[0].modified_ms = Some(1_764_633_612_345);
    assert!(snapshot.validate().is_err());
    assert!(snapshot.encode().is_err());
}

#[test]
fn the_1_0_inventory_still_reads_as_1_3() {
    let bytes =
        std::fs::read(super::spec_dir().join("../compat/v1.0/inventory-snapshot.json")).unwrap();
    let old: InventorySnapshot = read_message(&bytes).unwrap();
    assert_eq!(old.v, V1_0);
    old.validate().unwrap();
    assert!(
        old.agents
            .iter()
            .all(|a| a.hook.is_none() && a.configs.is_empty())
    );
    assert!(
        agent_keys(&old)
            .iter()
            .all(|k| !ADDED.contains(&k.as_str()))
    );
    // The v1.0 example in `examples/` is the same snapshot.
    assert_eq!(example("inventory-snapshot.json"), old);
}
