use std::path::{Path, PathBuf};

use openmoat_hosts::{HookLayout, Location, McpSyntax};
use openmoat_protocol::inventory::HookInstall;
use openmoat_protocol::{Group, V1_2, V1_3, V1_4};
use serde_json::{Value, json};

use super::*;
use crate::commands::inventory::files::{self, Seen};
use crate::install::{HostConfig, Recorded};
use crate::mcp::servers;
use crate::protection::Level;

/// A host with one configuration directory whose hook file is JSON entries
/// and whose user-level MCP file is JSON that OpenMoat adds a remote server
/// to.
fn json_host() -> Host {
    Host::ALL
        .into_iter()
        .find(|h| {
            let spec = h.spec();
            spec.install.as_ref().is_some_and(|i| {
                let entries = matches!(i.hook_file, HookLayout::Entries(_));
                matches!(i.location, Location::OneDir) && entries
            }) && spec.mcp.as_ref().is_some_and(|m| {
                m.remote.is_some()
                    && m.user_reader.adds_at().is_some()
                    && m.user_reader.syntax() == McpSyntax::Json
            })
        })
        .unwrap()
}

/// A state directory whose `hosts.json` puts `host`'s configuration
/// directory at `dir`: every file read is the test's own.
fn set_up(root: &Path, host: Host, dir: &Path) -> (Home, HostConfig) {
    let home = Home::at(root.join("state"));
    std::fs::create_dir_all(home.root()).unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let mut recorded = Recorded::default();
    recorded
        .dirs
        .insert(host.id().to_owned(), dir.to_path_buf());
    recorded.save(&home).unwrap();
    let config = HostConfig::for_host(&home, host).unwrap();
    (home, config)
}

/// The agent's user-level MCP file.
fn mcp_file(home: &Home, host: Host) -> PathBuf {
    servers::sources(home, host, None)
        .unwrap()
        .into_iter()
        .find(|s| s.user)
        .unwrap()
        .path
}

/// `doc` with the server `name` defined at the JSON pointer `at`.
fn put(doc: &mut Value, at: &str, name: &str, entry: Value) {
    let mut here = doc;
    for part in at.trim_start_matches('/').split('/') {
        here = here
            .as_object_mut()
            .unwrap()
            .entry(part)
            .or_insert_with(|| json!({}));
    }
    here.as_object_mut().unwrap().insert(name.to_owned(), entry);
}

/// The agent as `collect` reads it under `key`, its files from the test's
/// directory.
fn agent(home: &Home, config: &HostConfig, key: Option<&OrgKey>) -> collect::Agent {
    let recorded = Recorded::load(home).unwrap();
    let binary = home.root().join("openmoat");
    let state = config.state(&binary);
    let seen = Seen {
        home,
        binary: &binary,
        lock: None,
        recorded: &recorded,
        key,
    };
    collect::Agent {
        id: config.host.id(),
        name: config.host.display_name(),
        present: true,
        version: Some("2.1.3".into()),
        hook_installed: false,
        hook_liveness: None,
        hook: Some(HookInstall::Missing),
        hook_trust: None,
        protection: collect::AgentProtection {
            level: Level::NotSetUp,
            tier: "none",
            score: None,
            reason: Some(format!("{} has no hook", config.settings_path.display())),
            required_met: None,
        },
        files: files::of(&seen, config, &state),
    }
}

fn inventory(agent: collect::Agent, servers: Vec<collect::McpServer>, error: String) -> Inventory {
    Inventory {
        format: collect::FORMAT,
        openmoat_version: "0.33.0",
        generated_ms: 1_700_000_000_000,
        machine: collect::Machine {
            name: Some("alice-laptop".into()),
            os: "macos",
            arch: "aarch64",
        },
        agents: vec![agent],
        run_tiers: Vec::new(),
        foreign_hooks: collect::ForeignHooks {
            mode: "hold",
            recorded: 0,
            waiting: 0,
            holding: 0,
        },
        mcp_servers: servers,
        mcp_proxied: Vec::new(),
        policy: collect::PolicyState {
            sha256: None,
            version: None,
            source: "local",
            team: None,
            managed: Some(collect::Team {
                name: "layer-of-the-administrator".into(),
                serial: 3,
                signer: "layer-of-the-administrator".into(),
                manifest_sha256: "cd".repeat(32),
                pending_serial: None,
            }),
            packs: Vec::new(),
            deny_rules: 1,
            allow_rules: 0,
            review_rules: 0,
            error: Some(error),
        },
        lock: collect::LockState {
            present: false,
            intact: false,
            pinned: 0,
            drifted: 0,
        },
        audit: collect::AuditState {
            events: None,
            signing_key: None,
            verifier_key: None,
            checkpoint: None,
        },
    }
}

fn machine() -> MachineId {
    MachineId::new("m_01hx").unwrap()
}

fn every_group() -> Share {
    Share::parse(Group::ALL.iter().map(|g| g.name()), true).unwrap()
}

/// A home holding a token, a client's name in the moved configuration
/// directory, an MCP server named after a host, a policy error and a
/// protection reason naming paths: none of them reaches the JSON Cloud
/// receives, even with every group on.
#[test]
fn the_snapshot_carries_no_path_name_or_error_text() {
    let host = json_host();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("clients").join("acme-corp").join("agent");
    let (home, config) = set_up(tmp.path(), host, &dir);
    // Made at run time, shaped like no known token.
    let token = format!("plain{}words{}", "-and-", 31_337);
    let server = "buildbox-7.corp";
    let at = host
        .spec()
        .mcp
        .as_ref()
        .unwrap()
        .user_reader
        .adds_at()
        .unwrap();
    let mcp_path = mcp_file(&home, host);
    let mut hook_doc = json!({ "env": { "API_TOKEN": token } });
    let entry = json!({ "command": "npx", "args": [format!("--token={token}")] });
    if mcp_path == config.settings_path {
        put(&mut hook_doc, at, server, entry);
    } else {
        let mut mcp_doc = json!({});
        put(&mut mcp_doc, at, server, entry);
        std::fs::create_dir_all(mcp_path.parent().unwrap()).unwrap();
        std::fs::write(&mcp_path, mcp_doc.to_string()).unwrap();
    }
    std::fs::create_dir_all(config.settings_path.parent().unwrap()).unwrap();
    std::fs::write(&config.settings_path, hook_doc.to_string()).unwrap();

    let key = OrgKey::new(&[7; OrgKey::LEN]);
    let agent = agent(&home, &config, Some(&key));
    assert!(agent.files.iter().any(|f| f.path.contains("acme-corp")));
    let listed = collect::McpServer {
        host: host.id().into(),
        name: server.into(),
        file: mcp_path.to_string_lossy().into_owned(),
        pinned: false,
        digest: None,
        release: None,
        protected: Some(false),
    };
    let error = format!("cannot parse {}: token {token}", dir.display());
    let inv = inventory(agent, vec![listed], error);
    let hosted = [(host.id(), HostedMcp::Missing)];
    let sent = snapshot(
        &inv,
        &machine(),
        Some(&key),
        &every_group(),
        CURRENT,
        &hosted,
    )
    .unwrap();
    let json = String::from_utf8(sent.encode().unwrap()).unwrap();
    let root = tmp.path().to_string_lossy().into_owned();
    for needle in [
        "acme-corp",
        "clients",
        "buildbox",
        token.as_str(),
        "alice-laptop",
        root.as_str(),
        "cannot parse",
        "has no hook",
        "npx",
        "layer-of-the-administrator",
    ] {
        assert!(!json.contains(needle), "{needle} in {json}");
    }
    // What it says instead: the files by name, moved, with keyed digests,
    // and the server by its keyed hash.
    let configs = &sent.agents[0].configs;
    assert_ne!(configs.len(), 0);
    assert!(
        configs
            .iter()
            .filter(|c| c.scope == openmoat_protocol::inventory::ConfigScope::User)
            .all(|c| c.moved)
    );
    assert!(configs.iter().any(|c| c.digest.is_some()));
    assert_eq!(sent.mcp.servers_hashed.len(), 1);
    assert!(!sent.policy.loads);
}

/// The Hosted MCP entry is read from the agent's own MCP file for the
/// address given: connected when an entry reaches it, missing when none
/// does, unknown when the file cannot be read, and absent when the Cloud
/// runs no Hosted MCP server.
#[test]
fn hosted_mcp_is_connected_missing_or_unknown() {
    let host = json_host();
    let tmp = tempfile::tempdir().unwrap();
    let (home, config) = set_up(tmp.path(), host, &tmp.path().join("agent"));
    let inv = inventory(agent(&home, &config, None), Vec::new(), String::new());
    let url = "https://cloud.example/mcp";
    let found = |url: Option<&str>| hosted(&home, &inv, url);
    assert_eq!(found(Some(url)), [(host.id(), HostedMcp::Missing)]);
    assert!(found(None).is_empty(), "no Hosted MCP server, no entry");

    let mcp = host.spec().mcp.as_ref().unwrap();
    let entry = mcp.remote.and_then(|form| form.streamable(url)).unwrap();
    let mut doc = json!({});
    put(
        &mut doc,
        mcp.user_reader.adds_at().unwrap(),
        hosted::NAME,
        entry,
    );
    let path = mcp_file(&home, host);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, doc.to_string()).unwrap();
    assert_eq!(found(Some(url)), [(host.id(), HostedMcp::Connected)]);
    let elsewhere = "https://other.example/mcp";
    assert_eq!(found(Some(elsewhere)), [(host.id(), HostedMcp::Missing)]);

    std::fs::write(&path, "{ not json").unwrap();
    assert_eq!(found(Some(url)), [(host.id(), HostedMcp::Unknown)]);
}

/// The snapshot reads back strictly as the protocol's type (which refuses
/// any field it does not define) and validates; without `identities` it
/// carries no digest or hash, and for a 1.2 Cloud none of 1.3's fields.
#[test]
fn the_snapshot_reads_back_as_the_protocol_type() {
    let host = json_host();
    let tmp = tempfile::tempdir().unwrap();
    let (home, config) = set_up(tmp.path(), host, &tmp.path().join("agent"));
    std::fs::create_dir_all(config.settings_path.parent().unwrap()).unwrap();
    std::fs::write(&config.settings_path, "{}\n").unwrap();
    let listed = collect::McpServer {
        host: host.id().into(),
        name: "files".into(),
        file: String::new(),
        pinned: true,
        digest: None,
        release: None,
        protected: None,
    };
    let key = OrgKey::new(&[9; OrgKey::LEN]);
    let inv = inventory(
        agent(&home, &config, Some(&key)),
        vec![listed],
        String::new(),
    );
    let hosted = [(host.id(), HostedMcp::Connected)];

    let sent = snapshot(
        &inv,
        &machine(),
        Some(&key),
        &every_group(),
        CURRENT,
        &hosted,
    )
    .unwrap();
    let back: InventorySnapshot = serde_json::from_slice(&sent.encode().unwrap()).unwrap();
    assert_eq!(back, sent);
    back.validate().unwrap();
    assert_eq!(sent.agents[0].hosted_mcp, Some(HostedMcp::Connected));
    assert_eq!(sent.agents[0].mcp_pinned, Some(1));
    assert_eq!(sent.agents[0].hook, Some(HookInstall::Missing));

    assert!(sent.agents[0].configs.iter().any(|c| c.digest.is_some()));
    let plain = snapshot(
        &inv,
        &machine(),
        Some(&key),
        &Share::none(),
        CURRENT,
        &hosted,
    )
    .unwrap();
    assert!(plain.agents[0].configs.iter().all(|c| c.digest.is_none()));
    assert_ne!(plain.agents[0].configs.len(), 0);
    assert_eq!(plain.mcp.servers_hashed.len(), 0);

    let old = snapshot(&inv, &machine(), Some(&key), &every_group(), V1_2, &hosted).unwrap();
    assert_eq!(old.v, V1_2);
    for a in &old.agents {
        assert!(a.configs.is_empty() && a.hook.is_none() && a.hosted_mcp.is_none());
    }
}

/// The audit log's verifier key goes to a Cloud that reads 1.4, with no
/// group on, and to an older Cloud not at all; the signing key never goes.
#[test]
fn the_verifier_key_goes_only_to_a_cloud_that_reads_1_4() {
    let host = json_host();
    let tmp = tempfile::tempdir().unwrap();
    let (home, config) = set_up(tmp.path(), host, &tmp.path().join("agent"));
    std::fs::create_dir_all(config.settings_path.parent().unwrap()).unwrap();
    std::fs::write(&config.settings_path, "{}\n").unwrap();
    let signing = openmoat_audit::SigningKey::from_seed(&[5; 32]).unwrap();
    let vkey = signing.verifier().to_string();
    let mut inv = inventory(agent(&home, &config, None), Vec::new(), String::new());
    inv.audit.verifier_key = Some(vkey.clone());
    let sent = |receiver: Version, inv: &Inventory| {
        snapshot(inv, &machine(), None, &Share::none(), receiver, &[]).unwrap()
    };

    let now = sent(CURRENT, &inv);
    assert_eq!(now.v, CURRENT);
    assert!(now.v >= V1_4);
    let key = now.audit.verifier_key.as_ref().unwrap();
    assert_eq!(key.as_str(), vkey);
    assert_eq!(key.origin(), signing.verifier().name());
    assert_eq!(
        openmoat_audit::VerifierKey::parse(key.as_str()).unwrap(),
        *signing.verifier()
    );
    let json = String::from_utf8(now.encode().unwrap()).unwrap();
    let seed = signing.encode();
    let seed_hex = seed.lines().nth(1).unwrap();
    assert!(!json.contains(seed_hex), "the signing key was sent");

    for older in [V1_3, V1_2] {
        let old = sent(older, &inv);
        assert_eq!(old.v, older);
        assert_eq!(old.audit.verifier_key, None);
        let json = String::from_utf8(old.encode().unwrap()).unwrap();
        assert!(!json.contains("verifier_key"), "{older}: {json}");
    }

    // A key that does not check out is left out, never sent as text.
    inv.audit.verifier_key = Some(vkey.replacen('+', "+0", 1));
    assert_eq!(sent(CURRENT, &inv).audit.verifier_key, None);
}
