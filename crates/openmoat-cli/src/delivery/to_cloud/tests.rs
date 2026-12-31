use openmoat_audit::{NewEvent, SessionMark};
use openmoat_core::Decision;
use openmoat_protocol::Share;
use openmoat_protocol::ids::OrgSlug;
use openmoat_protocol::repository::RepositorySalt;
use openmoat_protocol::session::{SessionCause, SessionEdge};
use serde_json::Value;

use super::*;

mod servers;

const SESSION: &str = "5f2c1a9e-0b7d-4e3f-8a6c-1d2e3f4a5b6c";

/// A state directory with the default policy and an audit log, a project
/// whose `origin` is a GitHub remote, and Claude Code's directory, recorded
/// in `hosts.json`, with this session's transcript.
struct World {
    _dir: tempfile::TempDir,
    home: Home,
    project: String,
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    std::fs::create_dir_all(home.root()).unwrap();
    std::fs::write(home.policy_path(), openmoat_core::DEFAULT_POLICY).unwrap();
    crate::audit_key::open(&home).unwrap();
    let project = dir.path().join("proj");
    std::fs::create_dir_all(project.join(".git")).unwrap();
    std::fs::write(
        project.join(".git/config"),
        "[remote \"origin\"]\n\turl = git@github.com:acme/api.git\n",
    )
    .unwrap();
    let claude = dir.path().join("claude");
    let transcripts = claude.join("projects").join("p");
    std::fs::create_dir_all(&transcripts).unwrap();
    std::fs::write(
        transcripts.join(format!("{SESSION}.jsonl")),
        concat!(
            r#"{"type":"user","message":{"content":"a prompt that never leaves"}}"#,
            "\n",
            r#"{"type":"assistant","message":{"id":"m1","model":"claude-sonnet-4-5","usage":{"input_tokens":10,"output_tokens":4,"cache_read_input_tokens":2}}}"#,
            "\n",
        ),
    )
    .unwrap();
    std::fs::write(
        home.hosts_path(),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "dirs": { Host::ClaudeCode.id(): claude },
        }))
        .unwrap(),
    )
    .unwrap();
    World {
        project: crate::context::path_string(&project),
        home,
        _dir: dir,
    }
}

/// The session's start, then a fetch it ran, as the guard records them.
fn record(w: &World) -> Vec<Delivered> {
    let store = crate::audit_key::open_existing(&w.home).unwrap();
    let start = SessionMark {
        edge: SessionEdge::Start,
        cause: SessionCause::Startup,
        under_run: false,
        strict: true,
    };
    let row = |store: &Store, tool: &str, action: Option<&Action>, rule: &str| {
        store
            .record(&NewEvent {
                host: Host::ClaudeCode.id(),
                session_id: SESSION,
                call_id: None,
                cwd: Some(&w.project),
                tool,
                action,
                decision: &Decision::single(Verdict::Allow, rule, "ok"),
                latency_us: 1,
            })
            .unwrap();
    };
    row(
        &store.with_session_mark(Some(start)),
        "SessionStart",
        None,
        "session-start",
    );
    let store = crate::audit_key::open_existing(&w.home).unwrap();
    let fetch = Action::Fetch {
        url: "https://docs.example.org/x".to_owned(),
    };
    row(&store, "WebFetch", Some(&fetch), "default.net");
    store
        .export_after(AuditId(0), 10)
        .unwrap()
        .iter()
        .map(|e| Delivered::of(e, &openmoat_audit::KnownSecrets::default()).unwrap())
        .collect()
}

fn body(w: &World, groups: &[&str], salt: bool) -> Value {
    let share = Share::parse(groups.iter().copied(), false).unwrap();
    send(w, share, salt, V1_1, &record(w))
}

fn send(w: &World, share: Share, salt: bool, receiver: Version, records: &[Delivered]) -> Value {
    let settings = CloudSink {
        org: OrgSlug::new("acme-labs").unwrap(),
        share,
        full_text: false,
        repository_salt: salt.then(|| RepositorySalt::new(&"ab".repeat(32)).unwrap()),
        inventory: false,
        delivery_dir: w.home.root().join("delivery"),
    };
    let cloud = CloudBody {
        settings,
        key: OrgKey::new(&[7; OrgKey::LEN]),
        machine: MachineId::new("m_01hx").unwrap(),
        receiver,
        home: w.home.clone(),
    };
    serde_json::from_slice(&cloud.body(records, &[], 1_000).unwrap()).unwrap()
}

#[test]
fn each_group_on_adds_its_part_and_nothing_else() {
    let w = world();
    let b = body(&w, &["sessions", "taint", "usage", "identities"], true);
    let events = b["events"]["metadata_only"].as_array().unwrap();
    assert_eq!(b["sessions"][0]["edge"], "start");
    assert_eq!(b["sessions"][0]["cause"], "startup");
    assert_eq!(b["sessions"][0]["strict"], true);
    assert_eq!(b["sessions"][0]["session"], events[0]["call"]["session"]);
    assert_eq!(events[1]["taint"][0]["kind"], "untrusted_content");
    assert_eq!(events[1]["taint"][0]["rule"], "default.net");
    let repository = events[1]["call"]["repository"].as_str().unwrap();
    assert_eq!(repository.len(), 64);
    assert_eq!(b["usage"][0]["model"], "claude-sonnet-4-5");
    assert_eq!(
        (
            &b["usage"][0]["input"],
            &b["usage"][0]["output"],
            &b["usage"][0]["cached"]
        ),
        (&Value::from(10), &Value::from(4), &Value::from(2))
    );
    assert!(
        b["usage"][0].get("reasoning").is_none(),
        "not reported: {b}"
    );
    let raw = b.to_string();
    for leaked in [
        SESSION,
        "a prompt",
        "docs.example.org",
        "acme/api",
        &w.project,
    ] {
        assert!(!raw.contains(leaked), "`{leaked}` in {raw}");
    }
}

#[test]
fn with_every_group_off_the_batch_is_metadata_only_and_no_transcript_is_read() {
    let w = world();
    let b = body(&w, &[], true);
    for key in ["sessions", "usage"] {
        assert!(b.get(key).is_none(), "{key}: {b}");
    }
    let events = b["events"]["metadata_only"].as_array().unwrap();
    assert!(events.iter().all(|e| e.get("taint").is_none()));
    assert!(events.iter().all(|e| e["call"].get("repository").is_none()));
    assert!(!w.home.root().join("delivery/usage.json").exists());
    // `identities` without a salt makes no repository hash.
    let b = body(&w, &["identities"], false);
    assert!(
        b["events"]["metadata_only"][1]["call"]
            .get("repository")
            .is_none()
    );
}
