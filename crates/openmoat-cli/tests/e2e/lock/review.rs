//! Re-pinning over a changed policy shows the change first: the diff against
//! the policy as last accepted, then the never-widen check (ADR-111). A
//! narrowing is a `y`; a loosening, or a change whose previous version is
//! unknown, also needs `--accept-widening`. Hook files are re-pinned as before.

use std::process::Output;

use serde_json::Value;

use super::{guard_read_src, policy_path, sandbox, settings_path};
use crate::common::{OK, Sandbox, USAGE, output, text};

const QUESTION: &str = "re-pin the lock? [y/N]";
const NOT_CHANGED: &str = "the lock was not changed";

/// `openmoat` with `args`, as a person at a terminal typing `typed`.
fn typing(sb: &Sandbox, args: &[&str], typed: &str) -> Output {
    output(
        sb.command().args(args).env("MOAT_ASSUME_TTY", "1"),
        Some(typed),
    )
}

/// The installed policy with `from` replaced by `to`, once, as an editor would.
fn replace(sb: &Sandbox, from: &str, to: &str) {
    let policy = std::fs::read_to_string(policy_path(sb)).unwrap();
    assert!(policy.contains(from), "{from} not in the policy");
    std::fs::write(policy_path(sb), policy.replacen(from, to, 1)).unwrap();
}

fn accepted_copy(sb: &Sandbox) -> std::path::PathBuf {
    sb.home.join(".moat/policy.accepted.yaml")
}

/// Every call is denied until the person re-pins.
fn still_denied(sb: &Sandbox) {
    assert_eq!(guard_read_src(sb)["permissionDecision"], "deny");
}

#[test]
fn init_keeps_a_copy_of_the_policy_it_pinned() {
    let sb = sandbox();
    assert_eq!(
        std::fs::read(accepted_copy(&sb)).unwrap(),
        std::fs::read(policy_path(&sb)).unwrap()
    );
}

#[test]
fn hook_drift_alone_is_re_pinned_without_a_question() {
    let sb = sandbox();
    let mut settings: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&sb)).unwrap()).unwrap();
    settings["hooks"] = Value::Null;
    std::fs::write(settings_path(&sb), settings.to_string()).unwrap();
    let out = sb.moat_as_person(&["doctor", "--accept"]);
    let report = text(&out);
    assert!(!report.contains(QUESTION), "{report}");
    assert!(report.contains("re-pinning over:"), "{report}");
    assert!(report.contains("lock re-pinned"), "{report}");
}

#[test]
fn a_narrowing_shows_the_diff_and_asks() {
    let sb = sandbox();
    replace(&sb, "\"*\": defer", "\"*\": review");

    // No answer is no.
    let out = sb.moat_as_person(&["doctor", "--accept"]);
    let report = text(&out);
    assert!(report.contains("policy.yaml (last accepted)"), "{report}");
    assert!(report.contains("-  \"*\": defer"), "{report}");
    assert!(report.contains("+  \"*\": review"), "{report}");
    assert!(
        report.contains("Nothing here moves a call toward allow"),
        "{report}"
    );
    assert!(report.contains(QUESTION), "{report}");
    assert!(report.contains(NOT_CHANGED), "{report}");
    assert!(!report.contains("lock re-pinned"), "{report}");
    still_denied(&sb);

    let out = typing(&sb, &["doctor", "--accept"], "y\n");
    assert!(text(&out).contains("lock re-pinned"), "{}", text(&out));
    assert_eq!(guard_read_src(&sb)["permissionDecision"], "allow");
    // The copy follows the policy just accepted.
    assert_eq!(
        std::fs::read(accepted_copy(&sb)).unwrap(),
        std::fs::read(policy_path(&sb)).unwrap()
    );
}

#[test]
fn a_loosening_is_listed_and_needs_accept_widening() {
    let sb = sandbox();
    replace(&sb, "unattended: review", "unattended: defer");

    // A plain `y`, the usual reflex, accepts nothing.
    let out = typing(&sb, &["doctor", "--accept"], "y\n");
    let report = text(&out);
    assert!(
        report.contains("This change loosens your policy:"),
        "{report}"
    );
    assert!(report.contains("✖ widens: unattended"), "{report}");
    assert!(report.contains("--accept-widening"), "{report}");
    assert!(!report.contains(QUESTION), "{report}");
    assert!(!report.contains("lock re-pinned"), "{report}");
    still_denied(&sb);

    // With the flag it still asks.
    let out = sb.moat_as_person(&["doctor", "--accept", "--accept-widening"]);
    assert!(text(&out).contains("loosening included"), "{}", text(&out));
    assert!(!text(&out).contains("lock re-pinned"), "{}", text(&out));
    still_denied(&sb);

    let out = typing(&sb, &["doctor", "--accept", "--accept-widening"], "y\n");
    assert!(text(&out).contains("lock re-pinned"), "{}", text(&out));
    assert_eq!(guard_read_src(&sb)["exit"], OK);
}

#[test]
fn a_deny_rule_removed_is_a_loosening() {
    let sb = sandbox();
    let mut policy: Value =
        openmoat_core::yaml::from_str(&std::fs::read_to_string(policy_path(&sb)).unwrap()).unwrap();
    let removed = policy["deny"].as_array_mut().unwrap().remove(0);
    std::fs::write(
        policy_path(&sb),
        openmoat_core::yaml::to_string(&policy).unwrap(),
    )
    .unwrap();
    let out = typing(&sb, &["doctor", "--accept"], "y\n");
    let report = text(&out);
    assert!(
        report.contains("This change loosens your policy:"),
        "{} removed: {report}",
        removed["id"]
    );
    assert!(report.contains(NOT_CHANGED), "{report}");
    still_denied(&sb);
}

#[test]
fn without_a_trusted_copy_the_previous_version_is_unknown() {
    for copy in [None, Some("version: 1\n")] {
        let sb = sandbox();
        match copy {
            // An older release kept none.
            None => std::fs::remove_file(accepted_copy(&sb)).unwrap(),
            // One changed by someone else is not trusted.
            Some(planted) => std::fs::write(accepted_copy(&sb), planted).unwrap(),
        }
        replace(&sb, "\"*\": defer", "\"*\": review");
        let out = typing(&sb, &["doctor", "--accept"], "y\n");
        let report = text(&out);
        assert!(
            report.contains("no copy of the version last accepted"),
            "{report}"
        );
        assert!(report.contains("OpenMoat's default"), "{report}");
        assert!(report.contains("--accept-widening"), "{report}");
        assert!(!report.contains("lock re-pinned"), "{report}");
        still_denied(&sb);

        let out = typing(&sb, &["doctor", "--accept", "--accept-widening"], "y\n");
        assert!(text(&out).contains("lock re-pinned"), "{}", text(&out));
        assert!(accepted_copy(&sb).is_file());
    }
}

#[test]
fn outside_a_terminal_nothing_is_accepted() {
    let sb = sandbox();
    replace(&sb, "unattended: review", "unattended: defer");
    for args in [
        &["doctor", "--accept"][..],
        &["doctor", "--accept", "--accept-widening"],
    ] {
        let out = sb.moat_stdin(args, "y\n");
        assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
        assert!(text(&out).contains("terminal"), "{}", text(&out));
        still_denied(&sb);
    }
}

#[test]
fn init_over_a_loosened_policy_needs_accept_widening() {
    let sb = sandbox();
    replace(&sb, "unattended: review", "unattended: defer");
    let out = typing(&sb, &["init", "--yes"], "y\n");
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(
        text(&out).contains("openmoat init --accept-widening"),
        "{}",
        text(&out)
    );
    still_denied(&sb);

    let out = typing(&sb, &["init", "--yes", "--accept-widening"], "y\n");
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(guard_read_src(&sb)["exit"], OK);
}
