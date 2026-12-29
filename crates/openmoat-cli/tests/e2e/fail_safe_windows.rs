//! The fail-safe tail of the hook commands `init` writes on Windows (ADR-109),
//! run by the shell each host runs them with: a guard that is missing or killed
//! exits 2 with a reason, the block these hosts read, and the guard's own
//! answers pass; and Codex's command never starts a PowerShell a project holds.
//! `fail_safe` is the same for POSIX shells.

use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Output;

use openmoat_hosts::{GuardCommand, Host};
use serde_json::{Value, json};

use crate::common::{DENY, OK, Sandbox, output, stderr, stdout, text};
use crate::hosts::{dir_of, hook_file, row, verdict};

/// The agents whose Windows command carries the tail.
const TAILED: [Host; 3] = [Host::Codex, Host::GeminiCli, Host::QwenCode];

/// What the tail says on stderr, and the guard itself never does.
const REASON: &str = "openmoat: the hook failed";

/// What Windows leaves of a guard that was ended: an exit code and no output.
/// `taskkill /F` gives 1, an access violation 0xC0000005.
const KILLED: [i32; 2] = [1, -1_073_741_819];

/// The command the host runs on Windows from its hook `entry`.
fn command_in(entry: &Value) -> String {
    let hook = &entry["hooks"][0];
    let command = hook.get("commandWindows").unwrap_or(&hook["command"]);
    command.as_str().unwrap().to_owned()
}

/// The command `init` would write for `host` with `binary` as the guard.
fn command_for(host: Host, binary: &Path) -> String {
    let install = host.spec().install.as_ref().unwrap();
    let root = std::env::var_os("SystemRoot").unwrap();
    let system = PathBuf::from(root).join("System32");
    let guard =
        GuardCommand::new(binary.to_string_lossy()).with_system_dir(system.to_string_lossy());
    let layout = install.hook_file.entries().unwrap();
    command_in(&layout.entry(&install.hooks[0], host.id(), &guard, false))
}

/// The command `init` wrote for `host` in `sb`.
fn installed(sb: &Sandbox, host: Host) -> String {
    let file = std::fs::read_to_string(hook_file(sb, host)).unwrap();
    let root: Value = serde_json::from_str(&file).unwrap();
    let event = host.spec().install.as_ref().unwrap().hooks[0].event;
    command_in(&root["hooks"][event][0])
}

/// `command` run in `dir` the way `host` runs it, with `payload` on stdin.
fn run(sb: &Sandbox, host: Host, command: &str, dir: &Path, payload: &str) -> Output {
    let mut cmd = if host == Host::Codex {
        // Exactly Codex rust-v0.166.0 build_command: /C followed by the whole
        // command line wrapped in raw double quotes, not argv quoting.
        let mut cmd = sb.command_at(Path::new("cmd.exe"));
        cmd.arg("/C").raw_arg(format!(r#""{command}""#));
        cmd
    } else {
        // `getShellConfiguration` of Gemini CLI 0.65.0 without `pwsh`; Qwen
        // Code's differs only in leaving the profile on.
        let mut cmd = sb.command_at(Path::new("powershell.exe"));
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", command]);
        // Every Windows session has it; without it PowerShell opens an `.exe`
        // as a document, apart from this console. cmd has a default of its own.
        cmd.env("PATHEXT", ".COM;.EXE;.BAT;.CMD");
        cmd
    };
    output(cmd.current_dir(dir), Some(payload))
}

/// A call of `host` the default policy denies, and one it lets go on.
fn denied_and_let_through(sb: &Sandbox, host: Host) -> [String; 2] {
    let secret = sb.home.join(".aws").join("credentials");
    let source = sb.project().join("src");
    match host {
        Host::Codex => ["cat ~/.ssh/id_rsa", "ls -la"].map(|c| crate::codex::shell("tail", c)),
        Host::GeminiCli => [
            crate::gemini_cli::payload(sb, "read_file", &json!({"file_path": secret})),
            crate::gemini_cli::payload(sb, "list_directory", &json!({"dir_path": source})),
        ],
        Host::QwenCode => [
            crate::qwen_code::payload(sb, "read_file", &json!({"file_path": secret})),
            crate::qwen_code::payload(sb, "list_directory", &json!({"path": source})),
        ],
        other => panic!("{other} has no Windows tail"),
    }
}

#[test]
fn a_missing_or_killed_guard_exits_two_with_a_reason() {
    for host in TAILED {
        let sb = Sandbox::bare(&[]);
        let mut guards = vec![sb.home.join("Missing Moat's %PATH% tools/openmoat.exe")];
        for code in KILLED {
            let killed = sb.home.join(format!("killed{code}.cmd"));
            std::fs::write(&killed, format!("@exit {code}\r\n")).unwrap();
            guards.push(killed);
        }
        for guard in guards {
            let out = run(&sb, host, &command_for(host, &guard), &sb.home, "{}");
            let what = format!("{host} {}: {}", guard.display(), text(&out));
            assert_eq!(out.status.code(), Some(DENY), "{what}");
            assert!(stderr(&out).contains(REASON), "{what}");
        }
    }
}

#[test]
fn the_guards_own_answers_pass() {
    for host in TAILED {
        let sb = Sandbox::installed(&[&dir_of(host)]);
        let command = installed(&sb, host);
        let [denied, let_through] = denied_and_let_through(&sb, host);
        for (payload, code) in [(denied, DENY), (let_through, OK)] {
            let out = run(&sb, host, &command, &sb.home, &payload);
            let what = format!("{host} {payload}: {}", text(&out));
            assert_eq!(out.status.code(), Some(code), "{what}");
            assert_eq!(
                verdict(&row(host.id()), &out) == "deny",
                code == DENY,
                "{what}"
            );
            assert!(!stderr(&out).contains(REASON), "{what}");
        }
    }
}

/// cmd looks for a bare name in the current directory before `PATH`, and Codex
/// starts its hooks in the session's directory: a cloned project's own
/// `powershell.exe` must not answer in the guard's place.
#[test]
fn a_projects_powershell_never_runs_codexs_hook() {
    let host = Host::Codex;
    let sb = Sandbox::installed(&[&dir_of(host)]);
    let project = sb.project();
    // Any program that is not PowerShell will do; this one names itself.
    std::fs::copy(
        env!("CARGO_BIN_EXE_openmoat"),
        project.join("powershell.exe"),
    )
    .unwrap();
    let bare = run(&sb, host, "powershell.exe --version", &project, "");
    assert!(stdout(&bare).starts_with("openmoat "), "{}", text(&bare));

    let [denied, _] = denied_and_let_through(&sb, host);
    let out = run(&sb, host, &installed(&sb, host), &project, &denied);
    assert_eq!(out.status.code(), Some(DENY), "{}", text(&out));
    assert_eq!(verdict(&row(host.id()), &out), "deny", "{}", text(&out));
}
