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

/// A file Windows or Git Bash opens by another spelling is decided as the file
/// itself, and the project's own files stay the project's.
#[cfg(windows)]
#[test]
fn another_spelling_of_a_windows_path_is_the_same_file() {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let project = sb.project();
    let ssh = sb.home.join(".ssh");
    std::fs::create_dir_all(&ssh).unwrap();
    std::fs::write(ssh.join("id_rsa"), "key").unwrap();
    std::fs::write(project.join("notes.txt"), "notes").unwrap();
    let slashed = |path: &std::path::Path| {
        let text = path.display().to_string();
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        text.replace('\\', "/")
    };
    let key = slashed(&ssh.join("id_rsa"));
    let (drive, rest) = key.split_once(":/").unwrap();
    let mounted = format!("/{}/{rest}", drive.to_lowercase());
    let read = |path: &str| {
        let payload = serde_json::json!({
            "session_id": "s-path", "cwd": project.to_string_lossy(),
            "hook_event_name": "PreToolUse", "tool_name": "Read",
            "tool_input": {"file_path": path}, "tool_use_id": "t1"
        });
        verdict_and_reason(&sb.guard(Host::ClaudeCode.id(), &payload.to_string()))
    };
    let back = key.replace('/', r"\");
    let mut spelled = vec![
        mounted.clone(),
        format!("/cygdrive{mounted}"),
        format!(r"\\?\{back}"),
        format!(r"\\localhost\{drive}$\{}", rest.replace('/', r"\")),
        format!("{back}::$DATA"),
        format!("{back}. "),
    ];
    // the 8.3 name, where the volume keeps them: resolved on disk
    let short = std::process::Command::new("cmd")
        .args(["/d", "/c", "for", "%I", "in"])
        .arg(format!("({})", ssh.display()))
        .args(["do", "@echo", "%~sI"])
        .output()
        .unwrap();
    let short = String::from_utf8_lossy(&short.stdout).trim().to_owned();
    if short.rsplit('\\').next().is_some_and(|n| n.contains('~')) {
        spelled.push(format!(r"{short}\id_rsa"));
    }
    for path in &spelled {
        let (verdict, reason) = read(path);
        assert_eq!(verdict, "deny", "{path}: {reason}");
        assert!(reason.contains("secrets-paths"), "{path}: {reason}");
    }
    let (verdict, reason) = sb.guard_bash("s-path", &project, &format!("cat '{mounted}'"));
    assert_eq!(verdict, "deny", "{reason}");
    let (verdict, reason) = read(r"\\?\GLOBALROOT\Device\NoSuchVolume\notes.txt");
    assert_eq!(verdict, "ask", "{reason}");

    let notes = slashed(&project.join("notes.txt"));
    let (drive, rest) = notes.split_once(":/").unwrap();
    for path in [notes.clone(), format!("/{}/{rest}", drive.to_lowercase())] {
        let (verdict, reason) = read(&path);
        assert_eq!(verdict, "allow", "{path}: {reason}");
    }
    let (verdict, reason) = sb.guard_bash("s-path", &project, "git status");
    assert_eq!(verdict, "allow", "{reason}");
}
