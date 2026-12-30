//! An account's own hook beside the administrator's: one of them decides each
//! call (ADR-178 §6).

use super::*;
use crate::remote_approvals;

/// A machine with the layer and both agents' hooks of every account.
fn machine(sb: Sandbox) -> Sandbox {
    put(&sb, RULES);
    for (host, hooks) in hosts() {
        put_hook(&sb, host, hooks);
    }
    sb
}

const HOST: Host = Host::ClaudeCode;

/// `host`'s call `id` of `command`; it carries no id where the host sends none.
fn call(sb: &Sandbox, host: Host, id: &str, command: &str) -> String {
    payload(sb, host, command).replace(
        "\"tool_use_id\":\"t1\"",
        &format!("\"tool_use_id\":\"{id}\""),
    )
}

fn system(sb: &Sandbox, host: Host, call: &str) -> String {
    decision(&output(&mut system_guard(sb, host), Some(call))).0
}

/// What the account's own hook answers; `defer` when it says nothing.
fn personal(sb: &Sandbox, host: Host, call: &str) -> String {
    decision(&sb.guard_homed(host.id(), call)).0
}

fn rows(sb: &Sandbox) -> usize {
    let shown = sb.moat(&["show", "--session", "s1", "--format", "json"]);
    crate::common::json(&shown).as_array().unwrap().len()
}

fn folder(sb: &Sandbox) -> PathBuf {
    sb.home.join(".moat/system-hook")
}

fn left(sb: &Sandbox) -> usize {
    fs::read_dir(folder(sb)).map_or(0, Iterator::count)
}

#[test]
fn one_decision_and_one_row() {
    let sb = machine(installed());
    for (n, (command, verdict)) in [("make deploy prod", "deny"), ("ls", "allow")]
        .into_iter()
        .enumerate()
    {
        let call = call(&sb, HOST, &format!("t{n}"), command);
        assert_eq!(system(&sb, HOST, &call), verdict);
        assert_eq!(personal(&sb, HOST, &call), "defer");
        assert_eq!(rows(&sb), n + 1);
        assert_eq!(left(&sb), 0);
    }
}

/// The agent starts both at once, so the account's own may be first.
#[test]
fn the_personal_hook_waits_for_the_marker() {
    let sb = machine(installed());
    let call = call(&sb, HOST, "t1", "make deploy prod");
    assert_eq!(system(&sb, HOST, &call), "deny");
    let marker = fs::read_dir(folder(&sb)).unwrap().next().unwrap().unwrap();
    let marker = marker.path();
    fs::remove_file(&marker).unwrap();
    let own = std::thread::scope(|scope| {
        let own = scope.spawn(|| personal(&sb, HOST, &call));
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&marker, "").unwrap();
        own.join().unwrap()
    });
    assert_eq!(own, "defer");
    assert_eq!(rows(&sb), 1);
}

/// A policy from a server took the file's place: the hook that is left holds.
#[test]
fn no_marker_means_the_personal_hook_decides() {
    let sb = machine(installed());
    let doctor = || text(&sb.moat(&["doctor", "--verbose"]));
    let call = call(&sb, HOST, "t1", "make deploy prod");
    assert!(!doctor().contains("did not answer beside"));
    assert_eq!(personal(&sb, HOST, &call), "deny");
    assert!(doctor().contains("did not answer beside"), "{}", doctor());
    // Once it answers again, there is nothing to say.
    assert_eq!(system(&sb, HOST, &call), "deny");
    assert_eq!(personal(&sb, HOST, &call), "defer");
    assert!(!doctor().contains("did not answer beside"));
}

#[test]
fn a_forged_marker_does_not_silence_the_system_hook() {
    let sb = machine(installed());
    let call = call(&sb, HOST, "t1", "make deploy prod");
    assert_eq!(system(&sb, HOST, &call), "deny");
    assert_eq!(left(&sb), 1);
    // The file it looks for is there before it starts.
    assert_eq!(system(&sb, HOST, &call), "deny");
    assert_eq!(rows(&sb), 2);
}

#[test]
fn without_a_call_id_both_decide() {
    let sb = machine(installed());
    let mut decided = 0;
    for (host, _) in hosts() {
        let call = payload(&sb, host, "make deploy prod").replace("\"tool_use_id\"", "\"other\"");
        assert!(!call.contains("tool_use_id"));
        assert_eq!(system(&sb, host, &call), "deny");
        assert_eq!(personal(&sb, host, &call), "deny");
        decided += 2;
        assert_eq!(rows(&sb), decided);
    }
    assert_eq!(left(&sb), 0);
}

#[test]
fn a_remote_approval_is_used_once_and_helps() {
    const COMMAND: &str = "npm install left-pad-pro";
    let sb = machine(Sandbox::installed_with_review(&[&dir_of(HOST)]));
    remote_approvals::connect(&sb);
    let both = |id: &str| {
        let call = call(&sb, HOST, id, COMMAND);
        (system(&sb, HOST, &call), personal(&sb, HOST, &call))
    };
    let answers = |own: &str| (own.to_owned(), "defer".to_owned());
    assert_eq!(both("t1"), answers("ask"));
    let sent = remote_approvals::requests(&sb);
    assert_eq!(sent.len(), 1, "{sent:?}");
    remote_approvals::answer(&sb, &sent[0], "approve", remote_approvals::APPROVER);
    assert_eq!(both("t2"), answers("allow"));
    assert_eq!(both("t3"), answers("ask"));
}

#[test]
fn the_marker_is_for_one_call_only() {
    let sb = machine(installed());
    let (one, two) = (
        call(&sb, HOST, "one", "make deploy prod"),
        call(&sb, HOST, "two", "make deploy prod"),
    );
    assert_eq!(system(&sb, HOST, &one), "deny");
    assert_eq!(personal(&sb, HOST, &two), "deny");
    // Nor is what the call returned, or another session's call, that one.
    let after = one.replace("\"PreToolUse\"", "\"PostToolUse\"");
    assert_ne!(after, one);
    personal(&sb, HOST, &after);
    assert_eq!(
        personal(&sb, HOST, &one.replace("\"s1\"", "\"s2\"")),
        "deny"
    );
    assert_eq!(personal(&sb, HOST, &one), "defer");
    assert_eq!(personal(&sb, HOST, &one), "deny");
}

#[test]
fn an_unwritable_folder_means_both_decide() {
    let sb = machine(installed());
    fs::write(folder(&sb), "").unwrap();
    let call = call(&sb, HOST, "t1", "make deploy prod");
    assert_eq!(system(&sb, HOST, &call), "deny");
    assert_eq!(personal(&sb, HOST, &call), "deny");
    assert_eq!(rows(&sb), 2);
}

/// Without an administrator's hook an account's own waits for nothing, and
/// leaves nothing.
#[test]
fn alone_the_personal_hook_decides_as_before() {
    let sb = installed();
    put(&sb, RULES);
    let call = call(&sb, HOST, "t1", "make deploy prod");
    assert_eq!(personal(&sb, HOST, &call), "deny");
    assert!(!folder(&sb).exists());
}

/// A file nobody took is removed a day later, not before.
#[test]
fn old_markers_are_removed() {
    let sb = machine(installed());
    let ask = |id: &str| system(&sb, HOST, &call(&sb, HOST, id, "ls"));
    ask("old");
    let old = fs::read_dir(folder(&sb)).unwrap().next().unwrap().unwrap();
    ask("new");
    assert_eq!(left(&sb), 2);
    let days_ago = std::time::SystemTime::now() - std::time::Duration::from_hours(48);
    let file = fs::File::options().write(true).open(old.path()).unwrap();
    file.set_modified(days_ago).unwrap();
    ask("newer");
    assert!(!old.path().exists());
    assert_eq!(left(&sb), 2);
}
