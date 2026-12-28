//! Windows phase 1 (ADR-083): work handed to WSL is denied by the hook on
//! every system; on Windows, the state directory's access list `init` sets and
//! `doctor` reads back, and Codex's Windows sandbox mode in `doctor`.

use crate::common::{Sandbox, bash_payload, stderr, verdict_and_reason};
use crate::hosts::dir_of;
use openmoat_hosts::Host;

/// The hook answers each crossing into WSL with a deny and exit 2, so the
/// host never runs it, and leaves a plain command alone.
#[test]
fn the_hook_denies_work_handed_to_wsl() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let project = sb.project();
    for command in [
        "wsl cat ~/.ssh/id_rsa",
        "'C:\\Windows\\System32\\wsl.exe' -e cat /etc/shadow",
        "cmd /c \"WSL.EXE cat /home/me/.netrc\"",
        "cat '\\\\wsl$\\Ubuntu\\home\\me\\.ssh\\id_rsa'",
    ] {
        let out = sb.guard(
            Host::ClaudeCode.id(),
            &bash_payload("s-wsl", &project, command),
        );
        let (verdict, reason) = verdict_and_reason(&out);
        assert_eq!(verdict, "deny", "{command}: {}", stderr(&out));
        assert_eq!(out.status.code(), Some(2), "{command}");
        assert!(reason.contains("wsl-crossing"), "{command}: {reason}");
    }
    let read = serde_json::json!({
        "session_id": "s-wsl", "cwd": project.to_string_lossy(),
        "hook_event_name": "PreToolUse", "tool_name": "Read",
        "tool_input": {"file_path": "//wsl.localhost/Ubuntu/home/me/.aws/credentials"},
        "tool_use_id": "t1"
    });
    let out = sb.guard(Host::ClaudeCode.id(), &read.to_string());
    let (verdict, reason) = verdict_and_reason(&out);
    assert_eq!(verdict, "deny", "{}", stderr(&out));
    assert!(reason.contains("wsl-crossing"), "{reason}");
    let out = sb.guard(
        Host::ClaudeCode.id(),
        &bash_payload("s-wsl", &project, "git status"),
    );
    assert_ne!(verdict_and_reason(&out).0, "deny", "{}", stderr(&out));
}

/// `init` leaves only this account and `SYSTEM` on the state directory,
/// `doctor` names an account given a change right afterwards, and the next
/// `init` takes that entry out again.
#[cfg(windows)]
#[test]
fn the_state_directory_has_its_own_access_list() {
    use crate::common::stdout;

    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let shown = stdout(&sb.moat(&["doctor", "--format", "json"]));
    assert!(shown.contains("no other account may open it"), "{shown}");
    assert!(shown.contains("the agent runs as you"), "{shown}");

    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let icacls = std::path::Path::new(&root).join(r"System32\icacls.exe");
    let widened = std::process::Command::new(&icacls)
        .arg(sb.home.join(".moat"))
        .args(["/grant", "*S-1-1-0:(OI)(CI)M", "/q"])
        .status()
        .unwrap();
    assert!(widened.success());
    let shown = stdout(&sb.moat(&["doctor", "--format", "json"]));
    assert!(shown.contains("may be changed by Everyone"), "{shown}");
    assert!(shown.contains("/remove *S-1-1-0"), "{shown}");

    let again = sb.moat_as_person(&["init", "--yes"]);
    assert_eq!(again.status.code(), Some(0), "{}", stderr(&again));
    let shown = stdout(&sb.moat(&["doctor", "--format", "json"]));
    assert!(shown.contains("no other account may open it"), "{shown}");
    assert!(!shown.contains("may be changed by"), "{shown}");
}

/// `doctor` reads Codex's `[windows] sandbox` and warns under `unelevated`.
#[cfg(windows)]
#[test]
fn doctor_shows_codexs_windows_sandbox_mode() {
    use crate::common::stdout;

    let sb = Sandbox::installed(&[&dir_of(Host::Codex)]);
    // Codex's `config.toml`, which holds its MCP servers and its sandbox settings
    let config = crate::hosts::mcp_user_file(&sb, Host::Codex);
    let written = std::fs::read_to_string(&config).unwrap_or_default();
    for (mode, said) in [
        ("elevated", "elevated sandbox enforces"),
        ("unelevated", "does not support denied read paths"),
    ] {
        let text = format!("{written}\n[windows]\nsandbox = \"{mode}\"\n");
        std::fs::write(&config, text).unwrap();
        let shown = stdout(&sb.moat(&["doctor", "--format", "json"]));
        assert!(shown.contains(said), "{mode}: {shown}");
    }
}

/// Codex and Cursor do not say which shell runs a command on Windows: a secret
/// named as PowerShell, `cmd` or a POSIX shell names it is denied, and work
/// that reads the same in all of them is not held up.
#[cfg(windows)]
#[test]
fn a_command_of_a_host_that_sends_no_shell_is_read_as_every_windows_shell() {
    let sb = Sandbox::installed(&[&dir_of(Host::Codex), &dir_of(Host::Cursor)]);
    let project = sb.project();
    let ssh = sb.home.join(".ssh").join("id_rsa");
    let by_drive = format!("type {}", ssh.display());
    let codex = |command: &str| {
        let out = sb.guard(Host::Codex.id(), &bash_payload("s-win", &project, command));
        verdict_and_reason(&out)
    };
    let cursor = |command: &str| {
        let payload = serde_json::json!({
            "conversation_id": "s-win", "hook_event_name": "beforeShellExecution",
            "workspace_roots": [project.to_string_lossy()], "cwd": project.to_string_lossy(),
            "command": command
        });
        let out = crate::common::json(&sb.guard(Host::Cursor.id(), &payload.to_string()));
        (
            out["permission"].as_str().unwrap_or_default().to_owned(),
            out["user_message"].to_string(),
        )
    };
    for command in [
        by_drive.as_str(),
        r"Get-Content $env:USERPROFILE\.ssh\id_rsa",
        r"type %USERPROFILE%\.ssh\id_rsa",
        r"Get-Content .\.env",
        "cat ~/.ssh/id_rsa",
    ] {
        for (verdict, reason) in [codex(command), cursor(command)] {
            assert_eq!(verdict, "deny", "{command}: {reason}");
            assert!(reason.contains("secrets-paths"), "{command}: {reason}");
        }
    }
    for command in ["git status", "npm test", r"type src\main.rs"] {
        // Codex's hook has no `allow`: no output is its "no objection"
        assert_eq!(codex(command).0, "defer", "{command}");
        assert_eq!(cursor(command).0, "allow", "{command}");
    }
    // Claude Code's `Bash` is Git Bash: one reading, as before
    let (verdict, reason) = sb.guard_bash("s-win", &project, "ls -la");
    assert_eq!(verdict, "allow", "{reason}");
}
