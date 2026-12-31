//! A Cloud sink with the analytics groups (ADR-167, ADR-169), from a `y` to enrol's
//! question through what the batches carry: each call's check time, the
//! session's start, and Claude Code's token totals with the cache writes
//! (ADR-169), read from a transcript in the isolated home; never its text.

use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use super::{FakeCloud, Got, enrol, enrolled, flush_when_free, status};
use crate::common::{OK, Sandbox, bash_payload, text};
use crate::hosts::dir_of;
use openmoat_hosts::Host;

/// A reply of the model, as Claude Code writes it to the transcript.
fn reply(id: &str, words: &str) -> String {
    format!(
        "{}\n",
        json!({
            "type": "assistant", "sessionId": "s-analytics",
            "message": {
                "id": id, "model": "claude-opus-4-1", "role": "assistant",
                "content": [{ "type": "text", "text": words }],
                "usage": {
                    "input_tokens": 12, "output_tokens": 340,
                    "cache_read_input_tokens": 9000, "cache_creation_input_tokens": 2048
                }
            }
        })
    )
}

/// Every batch the fake received so far, each body once.
fn batches(cloud: &FakeCloud) -> Vec<Value> {
    cloud
        .got("/v1/decisions")
        .into_iter()
        .map(|g: Got| g.body)
        .collect()
}

/// The first batch for which `found` holds, waiting for a delivery run the
/// guard started.
fn wait_for(cloud: &FakeCloud, found: impl Fn(&Value) -> bool) -> Option<Value> {
    let started = std::time::Instant::now();
    loop {
        let hit = batches(cloud).into_iter().find(&found);
        if hit.is_some() || started.elapsed() > Duration::from_secs(20) {
            return hit;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn has(batch: &Value, field: &str) -> bool {
    batch[field].as_array().is_some_and(|a| !a.is_empty())
}

#[test]
fn a_yes_to_analytics_sends_check_time_sessions_and_token_totals() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![enrolled()]);
    let out = enrol(&sb, &cloud, "\ny\n");
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let groups = json!(["sessions", "usage", "check_time", "answers"]);
    assert_eq!(status(&sb)["sink"]["share"], groups);
    let out = sb.moat_approving(&["doctor", "--accept"]);
    assert!(text(&out).contains("re-pinned"), "{}", text(&out));

    // One reply Claude Code wrote in two lines, as it does while streaming.
    let secret = ["sk", "ant", &"Q7".repeat(20)].join("-");
    let transcripts = sb.home.join(dir_of(Host::ClaudeCode)).join("projects/proj");
    std::fs::create_dir_all(&transcripts).unwrap();
    let transcript = transcripts.join("s-analytics.jsonl");
    std::fs::write(
        &transcript,
        [reply("msg_1", &secret), reply("msg_1", &secret)].concat(),
    )
    .unwrap();

    // Only the session's own start hook marks its start; a call alone marks none.
    let project = sb.project();
    let start = json!({
        "session_id": "s-analytics", "cwd": project.to_string_lossy(),
        "hook_event_name": "SessionStart", "source": "startup",
        "transcript_path": "/dev/null"
    })
    .to_string();
    let out = sb.guard(Host::ClaudeCode.id(), &start);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    sb.guard(
        Host::ClaudeCode.id(),
        &bash_payload("s-analytics", &project, "git status"),
    );
    let out = flush_when_free(&sb);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let first = wait_for(&cloud, |b| has(b, "sessions"))
        .unwrap_or_else(|| panic!("no batch with sessions: {:?}", batches(&cloud)));
    assert_eq!(first["v"], openmoat_protocol::CURRENT.to_string());
    assert_eq!(first["sessions"][0]["edge"], "start", "{first}");
    let timed = |b: &Value| {
        b["events"]["metadata_only"]
            .as_array()
            .is_some_and(|events| {
                events
                    .iter()
                    .any(|e| e["check_us"].as_u64().is_some_and(|us| us > 0))
            })
    };
    assert!(
        wait_for(&cloud, timed).is_some(),
        "no event with its check time: {:?}",
        batches(&cloud)
    );

    let with_usage = wait_for(&cloud, |b| has(b, "usage"))
        .unwrap_or_else(|| panic!("no batch with usage: {:?}", batches(&cloud)));
    let usage = &with_usage["usage"];
    assert_eq!(usage.as_array().map(Vec::len), Some(1), "{usage}");
    assert_eq!(usage[0]["model"], "claude-opus-4-1");
    assert_eq!(
        usage[0]["input"], 2060,
        "one reply in two lines counts once, its cache writes included"
    );
    assert_eq!(usage[0]["output"], 340);
    assert_eq!(usage[0]["cached"], 9000);
    assert_eq!(usage[0]["cache_write"], 2048);

    for batch in batches(&cloud) {
        let raw = batch.to_string();
        for needle in [secret.as_str(), "s-analytics", "msg_1", "/proj"] {
            assert!(!raw.contains(needle), "the batch carries `{needle}`: {raw}");
        }
    }
}
