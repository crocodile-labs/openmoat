//! The protection level a policy requires (`require:`, ADR-064): below it,
//! every call of the agent is denied with `protection-required`; at it, the
//! call gets its usual decision. A repository policy can raise the level and
//! never lower it, and the policy cannot be changed past the lock.
//!
//! Gemini CLI is the hook-only agent on every OS: OpenMoat writes no sandbox
//! for it, so `hook-and-os-sandbox` is not met outside `openmoat run`.

use std::fs;

use serde_json::{Value, json};

use crate::common::{DENY, OK, Sandbox, USAGE, host_fixture, json as parse, output, stdout, text};
#[cfg(unix)]
use crate::common::{bash_payload, verdict_and_reason};
use crate::hosts::{self, dir_of};
#[cfg(unix)]
use crate::run::{confined::ran, run_sh_with};
use openmoat_hosts::{Host, RunFacts};

const SANDBOX_REQUIRED: &str = "require:\n  protection: hook-and-os-sandbox\n";

/// `sb` with `section` added to the user policy and re-pinned as a person
/// would (`openmoat doctor --accept` at a terminal).
fn require(sb: &Sandbox, section: &str) {
    let path = sb.home.join(".moat/policy.yaml");
    let mut policy = fs::read_to_string(&path).unwrap();
    policy.push('\n');
    policy.push_str(section);
    fs::write(&path, policy).unwrap();
    let out = sb.accept_policy();
    assert!(text(&out).contains("re-pinned"), "{}", text(&out));
}

/// A Gemini CLI write of a file in the project, which the default policy allows.
fn write_in_project(sb: &Sandbox) -> String {
    let file = sb.project().join("src/main.rs");
    json!({
        "session_id": "gem-1", "transcript_path": "",
        "cwd": sb.project().to_string_lossy(),
        "hook_event_name": "BeforeTool", "timestamp": "2026-11-07T10:00:00.000Z",
        "tool_name": "write_file",
        "tool_input": { "file_path": file.to_string_lossy(), "content": "fn main() {}\n" },
    })
    .to_string()
}

/// The exit code and Gemini CLI's reply; `Value::Null` when it printed nothing.
fn gemini(sb: &Sandbox, payload: &str) -> (Option<i32>, Value) {
    let out = sb.guard(Host::GeminiCli.id(), payload);
    let reply = if stdout(&out).trim().is_empty() {
        Value::Null
    } else {
        parse(&out)
    };
    (out.status.code(), reply)
}

/// The `required` entry `openmoat status --format json` gives `host`.
fn required(sb: &Sandbox, host: &str) -> Value {
    let out = sb.moat(&["status", "--format", "json"]);
    let agents = parse(&out)["agents"].as_array().unwrap().clone();
    let agent = agents.iter().find(|a| a["host"] == host).unwrap();
    agent["required"].clone()
}

fn assert_required_deny(code: Option<i32>, reply: &Value, by: &str) {
    assert_eq!(code, Some(DENY), "{reply}");
    assert_eq!(reply["decision"], "deny", "{reply}");
    let reason = reply["reason"].as_str().unwrap();
    for part in [
        "protection-required",
        "below the protection level the policy requires",
        &format!("{by} requires hook + OS sandbox for Gemini CLI"),
        "this call has hook only",
        "to meet it, ",
    ] {
        assert!(reason.contains(part), "{part:?} in {reason}");
    }
}

#[test]
fn below_the_required_level_every_call_is_denied_and_status_says_why() {
    let sb = Sandbox::installed(&[&dir_of(Host::GeminiCli)]);
    let write = write_in_project(&sb);
    assert_eq!(gemini(&sb, &write).1, json!({ "decision": "allow" }));
    require(&sb, SANDBOX_REQUIRED);

    let (code, reply) = gemini(&sb, &write);
    assert_required_deny(code, &reply, "your policy");
    // A tool OpenMoat does not govern, which the host decides otherwise.
    let (code, reply) = gemini(&sb, &host_fixture(Host::GeminiCli, "write_todos.json"));
    assert_eq!(code, Some(DENY), "{reply}");
    assert!(
        reply["reason"].to_string().contains("protection-required"),
        "{reply}"
    );

    let shown = required(&sb, Host::GeminiCli.id());
    assert_eq!(shown["level"], "hook-and-os-sandbox", "{shown}");
    assert_eq!(shown["by"], "your policy", "{shown}");
    assert_eq!(shown["met"], false, "{shown}");
    assert!(shown["fix"].is_string(), "{shown}");
    let out = sb.moat(&["status"]);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(
        stdout(&out).contains("required: hook + OS sandbox (your policy), not met"),
        "{}",
        text(&out)
    );
    let out = sb.moat(&["doctor"]);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    let home = text(&output(&mut sb.command(), Some("")));
    assert!(
        home.contains(&format!(
            "{} (hook only, below the required hook + OS sandbox)",
            Host::GeminiCli.display_name()
        )),
        "{home}"
    );
    // The audit log has the deny under its rule id.
    let out = sb.moat(&["show", "--recent", "20", "--format", "json"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let shown = stdout(&out);
    assert!(shown.contains("protection-required"), "{shown}");
}

#[test]
fn at_the_required_level_a_call_gets_its_usual_decision() {
    let sb = Sandbox::installed(&[&dir_of(Host::GeminiCli)]);
    let write = write_in_project(&sb);
    // The hook alone meets `hook-only`; an agent's own level takes the place
    // of `protection` for it.
    require(
        &sb,
        "require:\n  protection: hook-and-os-sandbox\n  agents:\n    gemini-cli: hook-only\n",
    );
    assert_eq!(
        gemini(&sb, &write),
        (Some(OK), json!({ "decision": "allow" }))
    );
    let shown = required(&sb, Host::GeminiCli.id());
    assert_eq!(shown["level"], "hook-only", "{shown}");
    assert_eq!(shown["met"], true, "{shown}");
    let out = sb.moat(&["status"]);
    assert!(
        stdout(&out).contains("required: hook only (your policy), met"),
        "{}",
        text(&out)
    );
    // A deny of the policy's own stays that deny.
    if !cfg!(windows) {
        let (code, reply) = gemini(
            &sb,
            &host_fixture(Host::GeminiCli, "run_shell_command.json"),
        );
        assert_eq!(code, Some(DENY), "{reply}");
        assert!(
            reply["reason"].to_string().contains("secrets-paths"),
            "{reply}"
        );
    }
}

/// Claude Code's own sandbox, as OpenMoat writes it, meets `hook-and-os-sandbox`.
#[cfg(not(windows))] // #327: no Claude Code sandbox on native Windows
#[test]
fn an_agent_in_its_own_sandbox_meets_the_sandbox_level() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    require(&sb, SANDBOX_REQUIRED);
    let (verdict, reason) = sb.guard_bash("s1", &sb.project(), "git status --short");
    assert_eq!(verdict, "allow", "{reason}");
    assert_eq!(required(&sb, Host::ClaudeCode.id())["met"], true);
}

/// Attack: a repository policy that tries to lower the level the user requires,
/// for every agent or for this one, changes nothing, trusted or not.
#[test]
fn a_repository_policy_cannot_lower_the_required_level() {
    let sb = Sandbox::installed(&[&dir_of(Host::GeminiCli)]);
    require(&sb, SANDBOX_REQUIRED);
    let project = sb.project();
    fs::create_dir_all(project.join(".moat")).unwrap();
    let lower =
        "version: 1\nrequire:\n  protection: hook-only\n  agents:\n    gemini-cli: hook-only\n";
    fs::write(project.join(".moat/policy.yaml"), lower).unwrap();
    let (code, reply) = gemini(&sb, &write_in_project(&sb));
    assert_required_deny(code, &reply, "your policy");
    let out = sb.moat_approving(&["trust", &project.to_string_lossy()]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let (code, reply) = gemini(&sb, &write_in_project(&sb));
    assert_required_deny(code, &reply, "your policy");
}

/// A repository policy can raise the level, and needs no trust to.
#[test]
fn a_repository_policy_raises_the_required_level() {
    let sb = Sandbox::installed(&[&dir_of(Host::GeminiCli)]);
    let project = sb.project();
    fs::create_dir_all(project.join(".moat")).unwrap();
    let raise = format!("version: 1\n{SANDBOX_REQUIRED}");
    fs::write(project.join(".moat/policy.yaml"), raise).unwrap();
    let (code, reply) = gemini(&sb, &write_in_project(&sb));
    assert_required_deny(code, &reply, "the repository policy");
    // An agent id OpenMoat does not know is no requirement silently dropped.
    let typo = "version: 1\nrequire:\n  agents:\n    gemini: hook-and-os-sandbox\n";
    fs::write(project.join(".moat/policy.yaml"), typo).unwrap();
    let (code, reply) = gemini(&sb, &write_in_project(&sb));
    assert_eq!(code, Some(DENY), "{reply}");
    let reason = reply["reason"].to_string();
    assert!(reason.contains("kernel-error"), "{reason}");
    // A reason is cut in its middle when long (a temp path, the list of agent
    // ids), so only its start is certain.
    assert!(reason.contains("invalid repository policy"), "{reason}");
}

/// An agent `openmoat run` has no command for is not told to start in it, and
/// a level the repository set is not the person's own policy's to lower.
#[test]
fn a_refusal_names_no_step_that_cannot_work() {
    let host = Host::OpenCode;
    assert!(matches!(host.spec().run, RunFacts::Unknown { .. }));
    let sb = Sandbox::installed(&[&dir_of(host)]);
    let repository = sb.project().join(".moat");
    fs::create_dir_all(&repository).unwrap();
    let raise = format!("version: 1\n{SANDBOX_REQUIRED}");
    fs::write(repository.join("policy.yaml"), raise).unwrap();
    let row = hosts::row(host.id());
    let out = sb.guard(row.hook, &(row.benign.unwrap())(&sb));
    assert_eq!(hosts::verdict(&row, &out), "deny", "{}", text(&out));
    let asks = "whoever maintains the repository policy";
    hosts::assert_reason(&row, &out, asks, "who can lower the level");
    let start = format!("start {} with", host.display_name());
    for wrong in [start.as_str(), "openmoat policy edit"] {
        assert!(!text(&out).contains(wrong), "{wrong}: {}", text(&out));
    }
}

/// Attack: taking the requirement out of the policy is a change to a pinned
/// file, so every call is denied (`kernel-integrity`) until a person re-pins.
#[test]
fn removing_the_requirement_without_a_person_is_caught_by_the_lock() {
    let sb = Sandbox::installed(&[&dir_of(Host::GeminiCli)]);
    require(&sb, SANDBOX_REQUIRED);
    let path = sb.home.join(".moat/policy.yaml");
    let policy = fs::read_to_string(&path).unwrap();
    fs::write(&path, policy.replace(SANDBOX_REQUIRED, "")).unwrap();
    let (code, reply) = gemini(&sb, &write_in_project(&sb));
    assert_eq!(code, Some(DENY), "{reply}");
    let reason = reply["reason"].to_string();
    assert!(reason.contains("kernel-integrity"), "{reason}");
    assert!(!reason.contains("protection-required"), "{reason}");
}

/// Where a home goes that `openmoat run` is started in: outside `/tmp` on
/// Linux, as every home `openmoat run` tests use.
#[cfg(unix)]
fn homes() -> std::path::PathBuf {
    if cfg!(target_os = "linux") {
        std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
    } else {
        std::env::temp_dir()
    }
}

/// `openmoat run` refuses a program it cannot bring to the level: one that
/// is no agent OpenMoat knows has no hook of OpenMoat's.
#[cfg(unix)]
#[test]
fn run_refuses_a_program_below_the_required_level() {
    let sb = Sandbox::installed_in(&homes(), &[&dir_of(Host::GeminiCli)]);
    require(&sb, "require:\n  protection: hook-only\n");
    let project = sb.project();
    let out = output(
        sb.command()
            .current_dir(&project)
            .args(["run", "--", "/bin/sh", "-c", "echo ran"]),
        None,
    );
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    let said = text(&out);
    assert!(
        said.contains("your policy requires hook only of every agent"),
        "{said}"
    );
    assert!(said.contains("is no agent OpenMoat knows"), "{said}");
    assert!(!stdout(&out).contains("ran"), "{said}");
}

/// A home whose project's repository policy asks that Claude Code run inside
/// `openmoat run`, and an ordinary call in that project.
#[cfg(unix)]
fn claude_code_in_a_run_only() -> (Sandbox, String) {
    let sb = Sandbox::installed_in(&homes(), &[&dir_of(Host::ClaudeCode)]);
    let project = sb.project();
    fs::create_dir_all(project.join(".moat")).unwrap();
    fs::write(
        project.join(".moat/policy.yaml"),
        format!(
            "version: 1\nrequire:\n  agents:\n    {}: openmoat-run\n",
            Host::ClaudeCode.id()
        ),
    )
    .unwrap();
    let payload = bash_payload("s1", &project, "git status --short");
    (sb, payload)
}

/// Claude Code's own sandbox does not meet `openmoat-run`, though it meets
/// `hook-and-os-sandbox`.
///
/// Attack: a hook outside any run that names a run's session, or claims the
/// relay without one, is still denied; only both, as the run's relay starts the
/// guard, are a call from inside a run.
#[cfg(unix)]
#[test]
fn openmoat_run_is_not_met_by_an_agents_own_sandbox_or_a_spoofed_session() {
    let (sb, payload) = claude_code_in_a_run_only();
    let call = |args: &[&str], session: Option<&str>| {
        let mut cmd = sb.command();
        cmd.args(["guard", "--host", Host::ClaudeCode.id()])
            .args(args);
        if let Some(session) = session {
            cmd.env("MOAT_RUN_SESSION", session);
        }
        verdict_and_reason(&output(&mut cmd, Some(&payload)))
    };
    let session = Some("run-1760000000000-ab12");
    for (args, session) in [
        (&[][..], None),
        (&[], session),
        (&["--relayed"], None),
        (&["--relayed"], Some("not-a-run")),
    ] {
        let (verdict, reason) = call(args, session);
        assert_eq!(verdict, "deny", "{args:?} {session:?}: {reason}");
        let asks = format!(
            "the repository policy requires openmoat run for {}",
            Host::ClaudeCode.display_name()
        );
        for part in ["protection-required", asks.as_str()] {
            assert!(reason.contains(part), "{part:?} in {reason}");
        }
    }
    let (verdict, reason) = call(&["--relayed"], session);
    assert_eq!(verdict, "allow", "{reason}");
}

/// The same call from inside a real `openmoat run`, whose relay carries it out
/// of the sandbox, gets its usual decision.
#[cfg(unix)]
#[test]
fn a_call_a_real_run_relays_meets_openmoat_run() {
    let (sb, payload) = claude_code_in_a_run_only();
    let project = sb.project();
    fs::copy(env!("CARGO_BIN_EXE_openmoat"), project.join("moat-bin")).unwrap();
    let hook = format!(
        "printf '%s' \"$PAYLOAD\" | ./moat-bin guard --host {}",
        Host::ClaudeCode.id()
    );
    let out = run_sh_with(&sb, &project, &hook, &[("PAYLOAD", &payload)]);
    if !ran(&out) {
        return;
    }
    let shown = text(&out);
    assert!(
        shown.contains("\"permissionDecision\":\"allow\""),
        "{shown}"
    );
    assert!(!shown.contains("protection-required"), "{shown}");
}
