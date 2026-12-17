use openmoat_audit::EventId;
use serde_json::{Value, json};

use super::*;

/// A state directory holding the default policy.
fn home() -> (tempfile::TempDir, Home, String) {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    std::fs::create_dir_all(home.root()).unwrap();
    std::fs::write(home.policy_path(), openmoat_core::DEFAULT_POLICY).unwrap();
    let project = dir.path().join("proj");
    std::fs::create_dir_all(&project).unwrap();
    let cwd = context::path_string(&project);
    (dir, home, cwd)
}

fn record(id: i64, cwd: &str, verdict: &str, action: Value, rules: &[&str]) -> Delivered {
    Delivered {
        id: EventId(id),
        ts_ms: id,
        host: Host::ClaudeCode.id().to_owned(),
        session_id: "s".to_owned(),
        call_id: None,
        cwd: Some(cwd.to_owned()),
        tool: "t".to_owned(),
        action,
        verdict: verdict.to_owned(),
        rules: rules.iter().map(|r| (*r).to_owned()).collect(),
        reasons: Vec::new(),
        latency_us: 0,
        hash: String::new(),
        prev_hash: String::new(),
    }
}

#[test]
fn a_fetch_and_a_secret_read_are_steps_and_a_plain_read_is_none() {
    let (_dir, home, cwd) = home();
    let secret = crate::home::user_home()
        .unwrap()
        .join(".ssh/id_rsa")
        .to_string_lossy()
        .into_owned();
    let records = [
        record(
            1,
            &cwd,
            "allow",
            json!({"fetch": {"url": "https://docs.example.org/x"}}),
            &["default.net"],
        ),
        record(
            2,
            &cwd,
            "review",
            json!({"fs_read": {"path": secret}}),
            &["secrets-paths"],
        ),
        record(
            3,
            &cwd,
            "allow",
            json!({"fs_read": {"path": format!("{cwd}/a.rs")}}),
            &[],
        ),
        // A denied fetch never ran, so it tainted nothing.
        record(
            4,
            &cwd,
            "deny",
            json!({"fetch": {"url": "https://docs.example.org/y"}}),
            &["default.net"],
        ),
    ];
    let steps = steps(&home, &records);
    let kinds = |id| {
        steps.get(&EventId(id)).map(|s| {
            s.iter()
                .map(|t| (t.kind, t.rule.as_str().to_owned()))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        kinds(1),
        Some(vec![(
            TaintKind::UntrustedContent,
            "default.net".to_owned()
        )])
    );
    assert_eq!(
        kinds(2),
        Some(vec![(TaintKind::SecretRead, SECRETS_PATHS.to_owned())])
    );
    assert_eq!(kinds(3), None);
    assert_eq!(kinds(4), None);
}

#[test]
fn a_call_without_a_directory_or_a_readable_action_has_no_step() {
    let (_dir, home, cwd) = home();
    let mut cwdless = record(
        1,
        &cwd,
        "allow",
        json!({"fetch": {"url": "https://x.org"}}),
        &["r"],
    );
    cwdless.cwd = None;
    let trimmed = record(2, &cwd, "allow", json!("[trimmed: 9 bytes]"), &["r"]);
    assert!(steps(&home, &[cwdless, trimmed]).is_empty());
}
