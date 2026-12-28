//! `openmoat cloud enrol <org> --pair <code>` (ADR-163), the command Cloud's
//! onboarding page shows, against the fake Cloud: approved on the page, the
//! machine sends at once; a bad or expired code keeps nothing.

use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::{FakeCloud, check_kept, delivery, enrolled, leave, send, status};
use crate::common::{OK, Sandbox, output, text};
use crate::hosts::dir_of;
use openmoat_hosts::Host;

/// `cloud enrol --pair` as a person, answering nothing: nothing is asked.
fn enrol_paired(sb: &Sandbox, cloud: &FakeCloud, code: &str) -> std::process::Output {
    let api = cloud.api();
    let mut cmd = sb.command();
    cmd.args(["cloud", "enrol", "acme-labs", "--pair", code, "--api", &api])
        .env("MOAT_ASSUME_TTY", "1");
    output(&mut cmd, Some(""))
}

/// Approved on the onboarding page, the machine sends at once: no question, no
/// `doctor --accept`, and the guard keeps deciding.
#[test]
fn a_paired_enrolment_sends_at_once() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![json!("pending"), enrolled()]);
    let out = enrol_paired(&sb, &cloud, "7KQM-4TXD");
    let shown = text(&out);
    assert_eq!(out.status.code(), Some(OK), "{shown}");
    for line in [
        "Your code   KQ7M-4TXD",
        "Approve only if your onboarding page shows the same code",
        "Waiting for approval on your onboarding page…",
        "is connected to Acme Labs",
        "Sending decision metadata now. Never your code, prompts or file contents.",
    ] {
        assert!(shown.contains(line), "missing `{line}`: {shown}");
    }
    for never in ["Continue?", "doctor --accept"] {
        assert!(!shown.contains(never), "`{never}` shown: {shown}");
    }
    assert_eq!(
        cloud.got("/v1/enrol/start")[0].body["pair_code"],
        "7KQM-4TXD"
    );
    check_kept(&sb);
    assert_eq!(status(&sb)["sink"]["accepted"], true);
    // Enrol itself started a delivery run, before any agent call: the run
    // saved the sink's place and, on its way out, the guard's hold.
    let ran = || delivery(&sb).join("cloud.json").is_file() && delivery(&sb).join("hold").is_file();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !ran() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(100));
    }
    assert!(ran(), "enrol started no delivery run");
    send(&sb, &cloud);
    leave(&sb, &cloud);
}

/// A code of another shape is refused before any request; one Cloud no longer
/// takes says it expired and how to go on, and keeps nothing.
#[test]
fn a_bad_or_expired_pairing_code_keeps_nothing() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let cloud = FakeCloud::start(vec![enrolled()]);
    let out = enrol_paired(&sb, &cloud, "7kqm 4txd");
    assert_ne!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(text(&out).contains("XXXX-XXXX"), "{}", text(&out));
    assert!(cloud.got("/v1/enrol/start").is_empty());

    let cloud = FakeCloud::refusing_start(410);
    let out = enrol_paired(&sb, &cloud, "7KQM-4TXD");
    assert_ne!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("This pairing code has expired."),
        "{}",
        text(&out)
    );
    assert!(!sb.home.join(".moat/delivery.yaml").exists());
    assert!(!delivery(&sb).join("cloud.token").exists());
}
