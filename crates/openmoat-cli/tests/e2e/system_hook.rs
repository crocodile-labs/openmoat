//! The hook a computer's administrator installs for every account (ADR-178),
//! as the guard it starts meets it. Debug builds take the account's home from
//! `MOAT_TEST_ACCOUNT_HOME` and the system's folders from
//! `MOAT_TEST_SYSTEM_ROOT`; real accounts and root are
//! `scripts/ci/managed-layer-root.sh`'s.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use openmoat_hosts::{GuardCommand, Host, Managed, ManagedHooks, Platform};
use serde_json::{Value, json};

use crate::common::{DENY, OK, PLATFORM, Sandbox, USAGE, bash_payload, output, stdout, text};
use crate::hosts::{dir_of, hook_file};
use crate::managed_layer::{RULES, layer_file, person_allows_make, put};

mod admin;
mod turn;

/// The variable debug builds take the account's home from.
const ACCOUNT_HOME: &str = "MOAT_TEST_ACCOUNT_HOME";
const LAYER_RULE: &str = "managed:corp:policy:no-deploy";

/// The hosts an administrator's hook is written for, from their specs.
fn hosts() -> Vec<(Host, &'static ManagedHooks)> {
    let found: Vec<_> = Host::ALL
        .into_iter()
        .filter_map(|host| match &host.spec().hook_off.managed {
            Managed::Written(hooks) if hooks.every_account => Some((host, hooks)),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 2);
    found
}

/// A home with both agents set up.
fn installed() -> Sandbox {
    let dirs: Vec<String> = hosts().iter().map(|(host, _)| dir_of(*host)).collect();
    let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
    Sandbox::installed(&dirs)
}

/// Where `hooks`' file is on `sb`'s machine.
fn managed_file(sb: &Sandbox, hooks: &ManagedHooks) -> PathBuf {
    let platform = if cfg!(target_os = "macos") {
        Platform::MacOs
    } else {
        PLATFORM
    };
    let mut files = hooks.files.iter();
    let file = files.find(|f| f.platforms.contains(&platform)).unwrap();
    sb.system_root().join(file.path.trim_start_matches('/'))
}

/// The arguments the administrator's hook of `host` starts the guard with for
/// a call.
fn system_args(host: Host) -> Vec<String> {
    let spec = &host.spec().install.as_ref().unwrap().hooks[0];
    GuardCommand::new("")
        .for_every_account()
        .for_entry(spec)
        .arg_list(host.id())
}

/// A shell call of `host`'s, in its own form.
fn payload(sb: &Sandbox, host: Host, command: &str) -> String {
    if host == Host::ClaudeCode {
        return bash_payload("s1", &sb.project(), command);
    }
    let args = json!({ "command": command, "description": "x" }).to_string();
    json!({ "sessionId": "s1", "timestamp": 1, "cwd": sb.project(), "toolName": "bash",
            "toolArgs": args })
    .to_string()
}

/// The administrator's guard for `host`, for the account whose home is `sb`'s.
fn system_guard(sb: &Sandbox, host: Host) -> Command {
    let mut command = sb.command();
    command.args(system_args(host)).env(ACCOUNT_HOME, &sb.home);
    command
}

fn ask(sb: &Sandbox, host: Host, command: &str) -> (String, String) {
    decision(&output(
        &mut system_guard(sb, host),
        Some(&payload(sb, host, command)),
    ))
}

/// The verdict and reason in either host's reply; `defer` for no output.
fn decision(out: &Output) -> (String, String) {
    let shown = stdout(out);
    if shown.trim().is_empty() && out.status.code() == Some(OK) {
        return ("defer".to_owned(), String::new());
    }
    let reply: Value = serde_json::from_str(&shown).unwrap_or_else(|_| panic!("{}", text(out)));
    let reply = reply.get("hookSpecificOutput").unwrap_or(&reply);
    let word = |key: &str| reply[key].as_str().unwrap_or_default().to_owned();
    (word("permissionDecision"), word("permissionDecisionReason"))
}

/// `out` is the reply `host` reads as a block, whole, for `why`.
fn assert_blocks(host: Host, out: &Output, why: &str) {
    assert_eq!(out.status.code(), Some(DENY), "{host}: {}", text(out));
    let reply: Value = serde_json::from_str(&stdout(out)).unwrap();
    let (verdict, reason) = decision(out);
    let expected = if host == Host::ClaudeCode {
        json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse",
                "permissionDecision": "deny", "permissionDecisionReason": reason } })
    } else {
        json!({ "permissionDecision": "deny", "permissionDecisionReason": reason })
    };
    assert_eq!(verdict, "deny");
    assert_eq!(reply, expected);
    assert!(reason.contains(why), "{host}: {why}: {reason}");
}

/// A call the policy allows, denied for `why` by both hosts' guards once
/// `change` was made to the command.
fn assert_all_block(sb: &Sandbox, change: impl Fn(&mut Command), why: &str) {
    for (host, _) in hosts() {
        let mut command = system_guard(sb, host);
        change(&mut command);
        let out = output(&mut command, Some(&payload(sb, host, "ls")));
        assert_blocks(host, &out, why);
    }
}

#[test]
fn another_home_is_denied() {
    let sb = installed();
    put(&sb, RULES);
    let other = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    assert_eq!(ask(&sb, Host::ClaudeCode, "ls").0, "allow");
    assert_all_block(
        &sb,
        |c| {
            c.env("HOME", &other.home);
        },
        "directory: HOME=",
    );
    assert_all_block(
        &sb,
        |c| {
            c.env("HOME", "");
        },
        "directory: HOME=",
    );
    // A policy of the account's own choosing under that home decides nothing.
    let rows = other.moat(&["show", "--session", "s1", "--format", "json"]);
    assert_eq!(crate::common::json(&rows).as_array().unwrap().len(), 0);
}

#[test]
fn another_moat_home_is_denied() {
    let sb = installed();
    put(&sb, RULES);
    let other = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    assert_all_block(
        &sb,
        |c| {
            c.env("MOAT_HOME", other.home.join(".moat"));
        },
        "directory: MOAT_HOME=",
    );
}

/// Without `HOME` the guard still knows what `~` means.
#[test]
fn home_unset_uses_the_account() {
    let sb = installed();
    put(&sb, RULES);
    for (host, _) in hosts() {
        let mut command = system_guard(&sb, host);
        command.env_remove("HOME").env_remove("USERPROFILE");
        let out = output(&mut command, Some(&payload(&sb, host, "cat ~/.ssh/id_rsa")));
        assert_blocks(host, &out, "secrets-paths");
    }
}

#[test]
fn a_linked_home_is_the_same_home() {
    let sb = installed();
    put(&sb, RULES);
    let link = sb.home.with_file_name("link");
    symlink(&sb.home, &link).unwrap();
    for (host, _) in hosts() {
        let mut command = system_guard(&sb, host);
        command
            .env("HOME", &link)
            .env("MOAT_HOME", link.join(".moat"));
        let out = output(&mut command, Some(&payload(&sb, host, "ls")));
        assert_eq!(decision(&out).0, "allow", "{}", text(&out));
    }
}

#[test]
fn an_account_without_state_is_denied() {
    let sb = Sandbox::bare(&[]);
    put(&sb, RULES);
    assert_all_block(&sb, |_| {}, "run `openmoat init`");
    assert!(!sb.home.join(".moat").exists(), "an agent's call set it up");
}

#[test]
fn an_unknown_account_is_denied() {
    let sb = installed();
    put(&sb, RULES);
    // An answer that is no home is nothing to decide with.
    assert_all_block(
        &sb,
        |c| {
            c.env(ACCOUNT_HOME, "").env_remove("HOME");
        },
        "kernel-error",
    );
}

#[test]
fn a_missing_layer_is_denied() {
    let sb = installed();
    assert_all_block(&sb, |_| {}, "kernel-integrity");
    assert_all_block(&sb, |_| {}, "installed OpenMoat's hook for every account");
    put(&sb, RULES);
    for (host, _) in hosts() {
        assert_eq!(ask(&sb, host, "ls").0, "allow");
    }
}

/// `host`'s administrator's file, as the hook renders it.
fn put_hook(sb: &Sandbox, host: Host, hooks: &ManagedHooks) -> PathBuf {
    let file = managed_file(sb, hooks);
    let mut root = json!({});
    let install = host.spec().install.as_ref().unwrap();
    let guard = GuardCommand::new(env!("CARGO_BIN_EXE_openmoat")).for_every_account();
    let layout = install.hook_file.entries().unwrap();
    layout
        .upsert(&mut root, "", host.id(), install.hooks, &guard, || true)
        .unwrap();
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, root.to_string()).unwrap();
    file
}

/// The hook's file alone is enough for a person's own hook and `openmoat run`
/// to stop as the administrator's hook does; and one that cannot be read.
#[test]
fn the_personal_hook_and_run_agree_when_the_layer_is_missing() {
    for (host, hooks) in hosts() {
        let sb = installed();
        let personal = |sb: &Sandbox| {
            let call = payload(sb, Host::ClaudeCode, "ls");
            sb.guard_homed(Host::ClaudeCode.id(), &call)
        };
        assert_eq!(decision(&personal(&sb)).0, "allow");
        let file = put_hook(&sb, host, hooks);
        assert_blocks(Host::ClaudeCode, &personal(&sb), "kernel-integrity");
        let mut run = sb.command();
        run.current_dir(sb.project())
            .args(["run", "--", "/usr/bin/true"]);
        let run = output(&mut run, None);
        assert_eq!(run.status.code(), Some(USAGE), "{}", text(&run));
        assert!(text(&run).contains("for every account"), "{}", text(&run));
        let status = crate::common::json(&sb.moat(&["managed", "status", "--format", "json"]));
        assert_eq!(status["state"], "unusable", "{status}");

        fs::write(&file, "{").unwrap();
        assert_blocks(Host::ClaudeCode, &personal(&sb), "kernel-integrity");
        // A person's own managed hook, and an administrator's file, ask for no layer.
        for other in ["{\"hooks\": {}}", "{\"disableAllHooks\": false}"] {
            fs::write(&file, other).unwrap();
            assert_eq!(decision(&personal(&sb)).0, "allow");
        }
    }
}

#[test]
fn without_the_personal_hook_the_layer_still_denies() {
    let sb = installed();
    put(&sb, RULES);
    for (host, _) in hosts() {
        let (verdict, reason) = ask(&sb, host, "make deploy prod");
        assert_eq!(verdict, "deny");
        assert!(reason.contains(LAYER_RULE), "{reason}");
    }
    // Deleting the hook is drift the lock reports: denied until `init`.
    fs::remove_file(hook_file(&sb, Host::ClaudeCode)).unwrap();
    for (host, _) in hosts() {
        for command in ["make deploy prod", "ls"] {
            let (verdict, reason) = ask(&sb, host, command);
            assert_eq!(verdict, "deny");
            assert!(reason.contains("kernel-integrity"), "{reason}");
        }
    }
}

#[test]
fn nothing_personal_lifts_a_deny_through_the_system_hook() {
    let sb = installed();
    put(&sb, RULES);
    person_allows_make(&sb);
    let args = ["allow", "make deploy prod", "--always"];
    sb.moat_approving(&args);
    for (host, _) in hosts() {
        assert_eq!(ask(&sb, host, "make docs").0, "allow");
        let (verdict, reason) = ask(&sb, host, "make deploy prod");
        assert_eq!(verdict, "deny");
        assert!(reason.contains(LAYER_RULE), "{reason}");
    }
}

#[test]
fn init_managed_and_uninstall_leave_the_system_hook() {
    let sb = installed();
    put(&sb, RULES);
    let files: Vec<(PathBuf, String)> = hosts()
        .into_iter()
        .map(|(host, hooks)| put_hook(&sb, host, hooks))
        .map(|file| (file.clone(), fs::read_to_string(file).unwrap()))
        .collect();
    let stays = |out: &Output| {
        assert_eq!(out.status.code(), Some(OK), "{}", text(out));
        let said = text(out);
        assert_eq!(
            said.matches("installed for every account").count(),
            2,
            "{said}"
        );
        for (file, before) in &files {
            assert_eq!(&fs::read_to_string(file).unwrap(), before);
        }
    };
    stays(&sb.moat_as_person(&["init", "--yes", "--managed", "--no-mcp-proxy"]));
    let doctor = text(&sb.moat(&["doctor", "--verbose"]));
    assert!(doctor.contains("cannot turn it off"), "{doctor}");
    stays(&sb.moat_as_person(&["uninstall"]));
    assert!(layer_file(&sb).exists());
}

#[test]
fn system_takes_no_other_way_to_name_a_state_directory() {
    let sb = installed();
    let other = Path::new("/h/.moat").to_str().unwrap();
    for more in [
        &["--home", other][..],
        &["--plugin"],
        &["--relayed"],
        &["--heartbeat"],
    ] {
        let host = Host::ClaudeCode;
        let out = output(
            system_guard(&sb, host).args(more),
            Some(&payload(&sb, host, "ls")),
        );
        assert_eq!(out.status.code(), Some(DENY), "{more:?}: {}", text(&out));
    }
}

/// An agent the account never set up has no hook of its own there, which is
/// no drift: the administrator's decides.
#[test]
fn an_agent_the_account_never_set_up_is_decided_too() {
    let [(claude, _), (other, _)] = hosts()[..] else {
        panic!("two hosts");
    };
    let sb = Sandbox::installed(&[&dir_of(other)]);
    put(&sb, RULES);
    assert!(!hook_file(&sb, claude).exists());
    assert_eq!(ask(&sb, claude, "ls").0, "allow");
    let (verdict, reason) = ask(&sb, claude, "make deploy prod");
    assert_eq!(verdict, "deny");
    assert!(reason.contains(LAYER_RULE), "{reason}");
}
