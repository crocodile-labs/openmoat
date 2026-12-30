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
        // A deny holds should the other guard be stopped before it answers.
        let own = if verdict == "deny" { "deny" } else { "defer" };
        assert_eq!(personal(&sb, HOST, &call), own);
        assert_eq!(rows(&sb), n + 1);
        assert_eq!(left(&sb), 0);
    }
}

/// Where the hooks look for the file of `call`, which it does not leave.
fn marker_of(sb: &Sandbox, call: &str) -> PathBuf {
    system(sb, HOST, call);
    let files = fs::read_dir(folder(sb)).unwrap();
    let mut files = files.map(|file| file.unwrap().path());
    let is_marker = |file: &PathBuf| !file.to_string_lossy().contains("missed-");
    let marker = files.find(is_marker).unwrap();
    fs::remove_file(&marker).unwrap();
    marker
}

/// The agent starts both at once, so the account's own may be first, and the
/// other may take longer than the wait for its file.
#[test]
fn the_personal_hook_waits_for_the_verdict() {
    let sb = machine(installed());
    let call = call(&sb, HOST, "t1", "ls");
    let marker = marker_of(&sb, &call);
    let mut held = fs::File::create(marker.with_extension("new")).unwrap();
    held.lock().unwrap();
    fs::rename(marker.with_extension("new"), &marker).unwrap();
    let own = std::thread::scope(|scope| {
        let own = scope.spawn(|| personal(&sb, HOST, &call));
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert!(!own.is_finished());
        std::io::Write::write_all(&mut held, b"defer").unwrap();
        drop(held);
        own.join().unwrap()
    });
    assert_eq!(own, "defer");
    assert_eq!(rows(&sb), 1);
}

/// The other guard was killed before it had recorded the call: its file has no
/// verdict, or a part of one, and nobody holds it.
#[test]
fn a_guard_that_ended_early_leaves_the_call_to_the_other() {
    for left_behind in [
        "",
        "al",
        "allowed",
        "allow and what is longer than a verdict",
    ] {
        let sb = machine(installed());
        for (command, verdict) in [("make deploy prod", "deny"), ("ls", "allow")] {
            let call = call(&sb, HOST, command, command);
            let marker = marker_of(&sb, &call);
            fs::write(&marker, left_behind).unwrap();
            let before = rows(&sb);
            let out = sb.guard_homed(HOST.id(), &call);
            assert_eq!(decision(&out).0, verdict, "{left_behind}: {}", text(&out));
            assert_eq!(rows(&sb), before + 1);
            assert!(!marker.exists());
        }
        assert!(text(&sb.moat(&["doctor", "--verbose"])).contains("did not answer beside"));
    }
}

/// It wrote its verdict and was killed before the agent had its answer.
#[test]
fn a_deny_or_a_review_is_repeated() {
    let sb = machine(installed());
    for (command, theirs, own) in [
        ("make deploy prod", "deny", "deny"),
        ("ls", "deny", "deny"),
        ("ls", "review", "ask"),
        ("ls", "allow", "defer"),
        ("ls", "defer", "defer"),
    ] {
        let call = call(&sb, HOST, theirs, command);
        let marker = marker_of(&sb, &call);
        fs::write(marker, theirs).unwrap();
        let before = rows(&sb);
        let out = sb.guard_homed(HOST.id(), &call);
        assert_eq!(decision(&out).0, own, "{command}: {theirs}");
        assert_eq!(
            text(&out).contains("administrator installed holds"),
            command == "ls" && own != "defer"
        );
        assert_eq!(rows(&sb), before);
    }
}

/// Nothing else is to be had from a file the account can write.
#[test]
fn a_forged_verdict_lifts_no_deny() {
    let sb = machine(installed());
    for (n, forged) in ["allow", "defer", "review"].into_iter().enumerate() {
        let call = call(&sb, HOST, forged, "make deploy prod");
        let marker = marker_of(&sb, &call);
        fs::write(marker, forged).unwrap();
        assert_eq!(personal(&sb, HOST, &call), "deny");
        assert_eq!(rows(&sb), 2 * (n + 1));
    }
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
    assert_eq!(personal(&sb, HOST, &call), "deny");
    assert_eq!(rows(&sb), 2);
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
    let answers = |system: &str, own: &str| (system.to_owned(), own.to_owned());
    assert_eq!(both("t1"), answers("ask", "ask"));
    let sent = remote_approvals::requests(&sb);
    assert_eq!(sent.len(), 1, "{sent:?}");
    remote_approvals::answer(&sb, &sent[0], "approve", remote_approvals::APPROVER);
    assert_eq!(both("t2"), answers("allow", "defer"));
    assert_eq!(both("t3"), answers("ask", "ask"));
}

#[test]
fn the_marker_is_for_one_call_only() {
    let sb = machine(installed());
    let (one, two) = (
        call(&sb, HOST, "one", "make deploy prod"),
        call(&sb, HOST, "two", "make deploy prod"),
    );
    assert_eq!(system(&sb, HOST, &one), "deny");
    // Each call this hook decides itself is one more row.
    let decides = |call: &str, yes: bool| {
        let before = rows(&sb);
        assert_eq!(personal(&sb, HOST, call), "deny");
        assert_eq!(rows(&sb) - before, usize::from(yes));
    };
    decides(&two, true);
    // Nor is what the call returned, or another session's call, that one.
    let after = one.replace("\"PreToolUse\"", "\"PostToolUse\"");
    assert_ne!(after, one);
    personal(&sb, HOST, &after);
    assert_eq!(
        personal(&sb, HOST, &one.replace("\"s1\"", "\"s2\"")),
        "deny"
    );
    decides(&one, false);
    decides(&one, true);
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

/// Killed while it decides, the other hook waiting for it: the system lets the
/// lock go, and the call is that one's.
#[test]
fn a_killed_guard_leaves_the_call_to_the_waiting_one() {
    let sb = machine(installed());
    let call = call(&sb, HOST, "t1", "make deploy prod");
    let mut guard = system_guard(&sb, HOST);
    guard.env("MOAT_TEST_STALL_AT", "lock");
    guard.stdin(std::process::Stdio::piped());
    let mut guard = guard.spawn().unwrap();
    std::io::Write::write_all(&mut guard.stdin.take().unwrap(), call.as_bytes()).unwrap();
    let own = std::thread::scope(|scope| {
        let own = scope.spawn(|| personal(&sb, HOST, &call));
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert!(!own.is_finished());
        guard.kill().unwrap();
        guard.wait().unwrap();
        own.join().unwrap()
    });
    assert_eq!(own, "deny");
    assert_eq!(rows(&sb), 1);
}
