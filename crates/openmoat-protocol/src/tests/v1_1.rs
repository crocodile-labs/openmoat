//! Protocol v1.1 (ADR-153): every addition is off unless its group is on,
//! a 1.1 sender writing for a 1.0 receiver leaves every addition out, the
//! repository key is one derivation for machines and CI, and the two shaped
//! texts hold only their shapes.

use openmoat_core::Verdict;
use regex::Regex;
use serde_json::Value;

use super::samples::{self, HOST, Masker, PATH, SESSION, needles, secret};
use super::schemas::schema;
use super::validator::Validator;
use crate::decision::{DecisionBatch, Events};
use crate::ids::{MachineId, ModelName, PackName, RuleId, Sha256Hex};
use crate::keyed::{CommandHash, McpServerHash, SessionHash};
use crate::names::{DisplayName, Names};
use crate::report::{ApplyFailure, ApplyOutcome, CheckDiffReport, MachineLeave, TeamApplyReport};
use crate::repository::{RepositoryHash, RepositoryKey, RepositorySalt, hkdf_sha256, identity};
use crate::session::{
    SessionCause, SessionEdge, SessionEvent, SessionUsage, ShadowMatch, TaintKind, TaintStep,
};
use crate::share::{Group, Limit, Message, Share};
use crate::version::{CURRENT, V1_0, V1_1};
use crate::{ProtocolError, read_message};

const SALT: &str = "0909090909090909090909090909090909090909090909090909090909090909";
const REMOTE: &str = "git@github.com:Acme/API.git";

fn every_group() -> Share {
    let names: Vec<&str> = Group::ALL.iter().map(|g| g.name()).collect();
    Share::parse(names, true).unwrap()
}

fn repository_key() -> RepositoryKey {
    RepositoryKey::derive(&samples::key(), &RepositorySalt::new(SALT).unwrap()).unwrap()
}

/// The metadata-only batch with every v1.1 addition filled in, names
/// included.
fn full_batch() -> DecisionBatch {
    let mut batch = samples::metadata_batch();
    let share = every_group();
    let session = SessionHash::of(&samples::key(), SESSION).unwrap();
    let Events::MetadataOnly(events) = &mut batch.events else {
        unreachable!()
    };
    for event in events.iter_mut() {
        event.call.repository = Some(RepositoryHash::of_remote(&repository_key(), REMOTE).unwrap());
        event.call.repository_previous = event.call.repository.clone();
        event.call.mcp_server = Some(McpServerHash::of(&samples::key(), "acme").unwrap());
        event.call.names = Some(Names {
            repository: DisplayName::masked(share.names().unwrap(), &Masker, "acme/api"),
            mcp_server: DisplayName::masked(share.names().unwrap(), &Masker, "acme"),
        });
        event.taint = vec![TaintStep {
            kind: TaintKind::SecretRead,
            rule: RuleId::new("secrets-paths").unwrap(),
        }];
        event.shadow = vec![ShadowMatch {
            rule: RuleId::new("team:ops:policy:no-upload").unwrap(),
            would: Verdict::Deny,
        }];
    }
    batch.sessions = vec![SessionEvent {
        session: session.clone(),
        agent: samples::agent(),
        ts_ms: 1_764_633_600_000,
        edge: SessionEdge::Start,
        cause: SessionCause::Startup,
        under_run: false,
        strict: true,
    }];
    batch.usage = vec![SessionUsage {
        session,
        agent: samples::agent(),
        ts_ms: 1_764_633_600_000,
        model: ModelName::new("Claude-Opus-4").ok(),
        input: Some(1_200),
        output: Some(340),
        cached: None,
        reasoning: None,
        cache_write: None,
    }];
    batch
}

/// Every key anywhere in `value`.
fn keys(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                out.push(k.clone());
                keys(v, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|v| keys(v, out)),
        _ => {}
    }
}

const ADDED: [&str; 8] = [
    "taint",
    "shadow",
    "sessions",
    "usage",
    "repository",
    "repository_previous",
    "mcp_server",
    "names",
];

#[test]
fn a_full_1_1_batch_fits_its_schema_and_round_trips() {
    let value = serde_json::to_value(full_batch()).unwrap();
    let errors = Validator::new(&schema("decision-batch")).validate(&value);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let back: DecisionBatch = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(back).unwrap(), value);
    let mut found = Vec::new();
    keys(&value, &mut found);
    for key in ADDED {
        assert!(found.iter().any(|k| k == key), "`{key}` missing");
    }
}

#[test]
fn a_1_1_sender_writes_a_1_0_receiver_none_of_the_additions() {
    let written = full_batch().written_for(V1_0).unwrap();
    assert_eq!(written.v, V1_0);
    let value = serde_json::to_value(&written).unwrap();
    let mut found = Vec::new();
    keys(&value, &mut found);
    for key in ADDED {
        assert!(!found.iter().any(|k| k == key), "`{key}` sent to 1.0");
    }
    // Exactly the v1.0 batch the same calls make.
    let mut plain = samples::metadata_batch();
    plain.v = V1_0;
    assert_eq!(written, plain);
    // A receiver at 1.1 gets everything 1.1 defines; at 1.2, the same.
    let mut at_1_1 = full_batch();
    at_1_1.v = V1_1;
    assert_eq!(full_batch().written_for(V1_1).unwrap(), at_1_1);
    assert_eq!(full_batch().written_for(CURRENT).unwrap(), full_batch());
    assert!(full_batch().written_for(crate::Version::new(2, 0)).is_err());
}

#[test]
fn the_inventory_and_an_approval_request_are_written_for_1_0_too() {
    let mut request = samples::approval_request(false);
    request.call.mcp_server = Some(McpServerHash::of(&samples::key(), "acme").unwrap());
    let written = request.written_for(V1_0).unwrap();
    assert_eq!(written.call.mcp_server, None);
    assert_eq!(written.v, V1_0);

    let example =
        std::fs::read(super::spec_dir().join("examples/inventory-snapshot.json")).unwrap();
    let mut inventory: crate::inventory::InventorySnapshot = read_message(&example).unwrap();
    inventory.grants = Some(crate::inventory::Grants {
        trusted_repositories: 1,
        allow_rules: 2,
        session_grants: 0,
        gate: true,
        decoys: 3,
        strict: false,
    });
    inventory.broker = Some(crate::inventory::Broker {
        brokered_secrets: 2,
        minted_active: 1,
    });
    inventory.mcp.servers_hashed = vec![McpServerHash::of(&samples::key(), "acme").unwrap()];
    let value = serde_json::to_value(&inventory).unwrap();
    let errors = Validator::new(&schema("inventory-snapshot")).validate(&value);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let written = inventory.written_for(V1_0).unwrap();
    assert!(written.grants.is_none() && written.broker.is_none());
    assert_eq!(written.mcp.servers_hashed, []);
}

#[test]
fn each_group_off_takes_out_only_what_it_adds() {
    let mut none = full_batch();
    none.limit(&Share::none());
    let mut plain = samples::metadata_batch();
    plain.v = CURRENT;
    assert_eq!(none, plain, "share: [] sends v1.0's metadata only");

    let only = |group: Group| {
        let mut batch = full_batch();
        batch.limit(&Share::parse([group.name()], false).unwrap());
        batch
    };
    let first = |batch: &DecisionBatch| match &batch.events {
        Events::MetadataOnly(events) => events[0].clone(),
        Events::FullText(_) => unreachable!(),
    };
    let taint = only(Group::Taint);
    assert!(!first(&taint).taint.is_empty() && first(&taint).shadow.is_empty());
    assert!(taint.sessions.is_empty() && taint.usage.is_empty());
    assert!(first(&taint).call.repository.is_none());
    let sessions = only(Group::Sessions);
    assert!(!sessions.sessions.is_empty() && sessions.usage.is_empty());
    let usage = only(Group::Usage);
    assert!(usage.sessions.is_empty() && !usage.usage.is_empty());
    let identities = only(Group::Identities);
    let call = first(&identities).call;
    assert!(call.repository.is_some() && call.mcp_server.is_some());
    assert!(call.names.is_none(), "names need share_names");
    let team = only(Group::Team);
    assert!(!first(&team).shadow.is_empty() && first(&team).taint.is_empty());
}

#[test]
fn with_every_group_on_and_names_off_no_text_of_a_call_leaves() {
    let mut batch = full_batch();
    let names_off: Vec<&str> = Group::ALL.iter().map(|g| g.name()).collect();
    batch.limit(&Share::parse(names_off, false).unwrap());
    let json = serde_json::to_string(&batch).unwrap();
    for needle in needles() {
        assert!(!json.contains(&needle), "carries `{needle}`: {json}");
    }
}

#[test]
fn the_share_list_is_checked() {
    assert!(Share::parse(["sessions", "taint"], false).is_ok());
    assert_eq!(Share::parse([], false).unwrap(), Share::none());
    for (list, names) in [
        (vec!["everything"], false),
        (vec!["Sessions"], false),
        (vec!["taint", "taint"], false),
        (vec!["usage"], true),
        (vec![""], false),
    ] {
        assert!(Share::parse(list.clone(), names).is_err(), "{list:?}");
    }
    let share = Share::parse(["team"], false).unwrap();
    assert!(share.sends::<TeamApplyReport>(V1_1));
    assert!(
        !share.sends::<TeamApplyReport>(V1_0),
        "held for a 1.0 receiver"
    );
    assert!(!share.sends::<CheckDiffReport>(V1_1), "its group is off");
    assert!(
        Share::none().sends::<MachineLeave>(V1_1),
        "leaving is no group"
    );
    assert!(!Share::none().sends::<MachineLeave>(V1_0));
}

#[test]
fn hkdf_matches_rfc_5869_and_the_repository_key_its_vector() {
    // RFC 5869 A.1, the first 32 bytes of its OKM.
    let ikm = [0x0b; 22];
    let salt: Vec<u8> = (0..=0x0c).collect();
    let info: Vec<u8> = (0xf0..=0xf9).collect();
    assert_eq!(
        crate::shaped::hex(&hkdf_sha256(&ikm, &salt, &info)),
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf"
    );
    // Organisation key 0x07 * 32, salt 0x09 * 32 (computed independently).
    let derived = hkdf_sha256(&[7; 32], &[9; 32], b"openmoat/ci/repository/v1");
    assert_eq!(
        crate::shaped::hex(&derived),
        "e6ab1b3aa0f9b4d921b3bc5c6f3a187a101bc4632a0776d76bff7e8974106d0d"
    );
    let machine = RepositoryHash::of_remote(&repository_key(), REMOTE).unwrap();
    assert_eq!(
        machine.as_str(),
        "eac09ff29904bf218eebaaca24b24ba59b3b7cfc7967eda902bdb27c11a9eac1"
    );
    // CI holds the derived key alone and makes the same hash.
    let ci = RepositoryKey::from_bytes(&derived);
    for remote in [
        REMOTE,
        "https://github.com/acme/api",
        "https://ci-bot:t0ken@GitHub.com:443/acme/api.git/",
        "ssh://git@github.com:22/acme/api.git",
    ] {
        assert_eq!(
            RepositoryHash::of_remote(&ci, remote).unwrap(),
            machine,
            "{remote}"
        );
    }
    // A new salt, another hash.
    let rotated = RepositoryKey::derive(
        &samples::key(),
        &RepositorySalt::new(&"0a".repeat(32)).unwrap(),
    )
    .unwrap();
    assert_ne!(
        RepositoryHash::of_remote(&rotated, REMOTE).unwrap(),
        machine
    );
    assert_eq!(format!("{ci:?}"), "RepositoryKey(..)");
}

#[test]
fn a_repository_hash_never_equals_another_hash_of_the_same_text() {
    let key = samples::key();
    let text = "github.com/acme/api";
    let repository =
        RepositoryHash::of_remote(&repository_key(), &format!("https://{text}")).unwrap();
    let under_org = [
        SessionHash::of(&key, text).unwrap().as_str().to_owned(),
        McpServerHash::of(&key, text).unwrap().as_str().to_owned(),
        CommandHash::of(&key, &samples::calls()[0])
            .unwrap()
            .as_str()
            .to_owned(),
    ];
    assert!(!under_org.contains(&repository.as_str().to_owned()));
    assert_ne!(
        SessionHash::of(&key, text).unwrap().as_str(),
        McpServerHash::of(&key, text).unwrap().as_str(),
        "a server hash is domain-separated from a session hash"
    );
}

#[test]
fn a_remote_is_reduced_to_its_host_and_path() {
    for (remote, expected) in [
        (
            "https://github.com/Acme/API.git",
            Some("github.com/acme/api"),
        ),
        (
            "git@gitlab.example:group/sub/repo",
            Some("gitlab.example/group/sub/repo"),
        ),
        (
            "https://u:p@host.example:8443/a/b/",
            Some("host.example/a/b"),
        ),
        ("/srv/git/repo.git", None),
        ("file:///srv/git/repo.git", None),
        ("../repo", None),
        ("https://github.com/", None),
        ("https://github.com/a/../b", None),
        ("C:\\repos\\x", None),
        ("C:repos/x", None),
        ("", None),
        ("https://github.com/a b", None),
    ] {
        assert_eq!(identity(remote).as_deref(), expected, "{remote}");
    }
    assert!(RepositoryHash::of_remote(&repository_key(), PATH).is_err());
}

#[test]
fn a_model_name_is_lower_cased_shaped_and_never_free_text() {
    assert_eq!(
        ModelName::new("GPT-5.1-Codex").unwrap().as_str(),
        "gpt-5.1-codex"
    );
    assert!(ModelName::new("anthropic/claude-sonnet-4:beta").is_ok());
    // A token of the allowed alphabet does pass, lower-cased: the 64
    // characters ADR-153 leaves open for a hostile project's model setting.
    for bad in [
        "",
        "a model",
        "ü",
        &"m".repeat(65),
        "Bearer x",
        "a\nb",
        "a@b",
        "a\\b",
    ] {
        let shown = format!("{:?}", ModelName::new(bad));
        assert!(shown.contains("Err"), "{bad:?} accepted");
    }
}

#[test]
fn a_display_name_has_its_shape_and_needs_share_names() {
    let pattern = Regex::new(DisplayName::PATTERN).unwrap();
    let max = crate::names::MAX_DISPLAY_NAME;
    for sample in [
        "acme/api",
        "acme",
        "my.server",
        "a:b",
        "/acme",
        "acme/",
        "a..b",
        "a b",
        "",
        "a//b",
        "é",
        HOST,
        PATH,
        &secret(),
        &"a".repeat(max),
        &"a".repeat(max + 1),
    ] {
        let by_schema = pattern.is_match(sample) && sample.chars().count() <= max;
        assert_eq!(DisplayName::check(sample), by_schema, "`{sample}`");
    }
    assert!(!DisplayName::check(PATH), "a path starts with /");
    // Masked first: a secret in a name is replaced, and what no longer fits
    // is left out.
    let share = Share::parse(["identities"], true).unwrap();
    let names = share.names().unwrap();
    assert_eq!(
        DisplayName::masked(names, &Masker, "acme/api")
            .unwrap()
            .as_str(),
        "acme/api"
    );
    assert_eq!(DisplayName::masked(names, &Masker, &secret()), None);
    assert!(
        Share::parse(["identities"], false)
            .unwrap()
            .names()
            .is_none()
    );
}

/// No code of the crate but `Share::parse` makes the proof that names are
/// shared, so no other path builds a display name.
#[test]
fn only_the_share_setting_makes_names_shareable() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut makers = Vec::new();
    let mut stack = vec![src];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().unwrap() != "v1_1.rs" {
                let text = std::fs::read_to_string(&path).unwrap();
                if text.contains("ShareNames(())") {
                    makers.push(path.file_name().unwrap().to_string_lossy().into_owned());
                }
            }
        }
    }
    assert_eq!(makers, ["share.rs"]);
}

#[test]
fn the_new_messages_read_their_version_first() {
    let leave = MachineLeave {
        v: CURRENT,
        machine: MachineId::new("m_01hx").unwrap(),
        ts_ms: 1,
    };
    let json = serde_json::to_vec(&leave).unwrap();
    assert_eq!(read_message::<MachineLeave>(&json).unwrap(), leave);
    let other = br#"{"v": "2.0", "machine": "m", "ts_ms": 1}"#;
    assert!(matches!(
        read_message::<MachineLeave>(other),
        Err(ProtocolError::Version { .. })
    ));
    let extra = br#"{"v": "1.1", "machine": "m", "ts_ms": 1, "hostname": "x"}"#;
    assert!(read_message::<MachineLeave>(extra).is_err());
    let report = TeamApplyReport {
        v: CURRENT,
        machine: MachineId::new("m_01hx").unwrap(),
        ts_ms: 1,
        team: PackName::new("ops").unwrap(),
        serial: 13,
        manifest_sha256: Sha256Hex::new(&"ab".repeat(32)).unwrap(),
        outcome: ApplyOutcome::Failed {
            reason: ApplyFailure::WrongSigner,
        },
    };
    let value = serde_json::to_value(&report).unwrap();
    assert_eq!(value["outcome"]["failed"]["reason"], "wrong_signer");
    let errors = Validator::new(&schema("team-apply-report")).validate(&value);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

fn enrolled(extra: &serde_json::Value) -> crate::enrol::Enrolled {
    let mut body = serde_json::json!({
        "org": "acme-labs", "machine": "m_01hx", "token": "t".repeat(40),
        "api": "https://api.openmoat.example"
    });
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    let result: crate::enrol::EnrolPollResult = read_message(
        serde_json::json!({ "v": "1.1", "status": { "enrolled": body } })
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    match result.status {
        crate::enrol::EnrolStatus::Enrolled(enrolled) => enrolled,
        other => panic!("{other:?}"),
    }
}

/// ADR-156: each key mode reads; a Cloud at 1.0 says none, which is
/// `customer_held`; the key Cloud sends never shows in `Debug`.
#[test]
fn the_enrolment_answer_says_who_holds_the_key() {
    use crate::enrol::KeyMode;
    let key = "4b".repeat(32);
    let cloud = enrolled(&serde_json::json!({
        "key_mode": "cloud_held", "org_key": key,
        "account_email": "maya@acme.example", "org_name": "Acme Labs"
    }));
    assert_eq!(cloud.key_mode(), KeyMode::CloudHeld);
    assert!(cloud.org_key.as_ref().unwrap().key().is_ok());
    assert_eq!(cloud.org_name.as_ref().unwrap().as_str(), "Acme Labs");
    let shown = format!("{cloud:?}");
    assert!(
        !shown.contains(&key) && shown.contains("OrgKeyHex(..)"),
        "{shown}"
    );
    let company = enrolled(&serde_json::json!({ "key_mode": "customer_held" }));
    assert_eq!(company.key_mode(), KeyMode::CustomerHeld);
    assert_eq!(company.org_key, None);
    assert_eq!(
        enrolled(&serde_json::json!({})).key_mode(),
        KeyMode::CustomerHeld
    );
    for bad in [
        serde_json::json!({ "org_key": "4B".repeat(32) }),
        serde_json::json!({ "org_key": "4b".repeat(31) }),
        serde_json::json!({ "key_mode": "vendor_held" }),
        serde_json::json!({ "account_email": "maya" }),
        serde_json::json!({ "org_name": "Acme\u{1b}[2J" }),
        serde_json::json!({ "org_name": "" }),
    ] {
        let body = serde_json::json!({ "v": "1.1", "status": { "enrolled": {
            "org": "acme-labs", "machine": "m_01hx", "token": "t".repeat(40),
            "api": "https://api.openmoat.example"
        } } });
        let mut body = body;
        for (k, v) in bad.as_object().unwrap() {
            body["status"]["enrolled"][k] = v.clone();
        }
        let read = read_message::<crate::enrol::EnrolPollResult>(body.to_string().as_bytes());
        assert!(read.is_err(), "{bad} accepted");
    }
}
