//! The policy layer the computer's administrator installs (ADR-177), as the
//! guard and `openmoat run` meet it. Debug builds read it below
//! `MOAT_TEST_SYSTEM_ROOT`, where the test's own account stands in for the
//! administrator; real ownership needs root and is not tested here.

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::common::{OK, Sandbox, USAGE, output, text, verdict_and_reason};
use crate::hosts::dir_of;
use crate::{packs, team_mode};
use openmoat_hosts::Host;

mod check;
pub mod install;

pub const RULES: &str = "version: 1\n\
    deny:\n  - id: no-deploy\n    shell: ['make deploy*']\n\
    review:\n  - id: release\n    shell: ['make release*']\n";

/// `sb`'s layer file, there or not.
pub fn layer_file(sb: &Sandbox) -> PathBuf {
    let path = if cfg!(target_os = "macos") {
        "Library/Application Support/OpenMoat Managed/policy.json"
    } else {
        "etc/openmoat-managed/policy.json"
    };
    sb.system_root().join(path)
}

pub fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Put a layer of `rules` in place as `openmoat managed install` leaves one.
pub fn put(sb: &Sandbox, rules: &str) {
    let manifest = format!(
        "format: openmoat-team-bundle-v1\nname: corp\nserial: 3\n\
         policy: {{ path: policy.yaml, sha256: {} }}\n",
        team_mode::hex(rules.as_bytes())
    );
    write(
        sb,
        &manifest,
        "",
        "security@corp.example ssh-ed25519 AAAA",
        rules,
    );
}

fn write(sb: &Sandbox, manifest: &str, signature: &str, signer: &str, rules: &str) {
    let file = layer_file(sb);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let top = sb.system_root();
    for folder in file.ancestors().skip(1).take_while(|f| f.starts_with(&top)) {
        set_mode(folder, 0o755);
    }
    let record = json!({
        "version": 1, "signer": signer, "manifest": manifest, "signature": signature,
        "files": { "policy": rules }, "installed_at_ms": 1_790_000_000_000_i64,
    });
    fs::write(&file, record.to_string()).unwrap();
    set_mode(&file, 0o644);
}

pub fn installed() -> Sandbox {
    Sandbox::installed(&[&dir_of(Host::ClaudeCode)])
}

fn bash(sb: &Sandbox, command: &str) -> (String, String) {
    sb.guard_bash("s1", &sb.project(), command)
}

/// The hook's answer for a tool OpenMoat does not govern.
fn todo(sb: &Sandbox) -> (String, String) {
    let payload = json!({
        "session_id": "s1", "cwd": sb.project(), "hook_event_name": "PreToolUse",
        "tool_name": "TodoWrite", "tool_input": { "todos": [] }, "tool_use_id": "t1",
    });
    let out = sb.guard(Host::ClaudeCode.id(), &payload.to_string());
    if text(&out).trim().is_empty() {
        return ("none".into(), String::new());
    }
    verdict_and_reason(&out)
}

fn assert_denied(sb: &Sandbox, command: &str, why: &str) {
    let (verdict, reason) = bash(sb, command);
    assert_eq!(verdict, "deny", "{reason}");
    assert!(reason.contains(why), "{reason}");
}

/// Add `section` to the person's policy and re-pin it.
fn person_adds(sb: &Sandbox, section: &str) {
    let path = sb.home.join(".moat/policy.yaml");
    let policy = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{policy}\n{section}")).unwrap();
    let out = sb.accept_policy();
    assert!(text(&out).contains("re-pinned"), "{}", text(&out));
}

/// Make the person's own policy allow every `make`, first of its rules.
pub fn person_allows_make(sb: &Sandbox) {
    let path = sb.home.join(".moat/policy.yaml");
    let policy = fs::read_to_string(&path).unwrap();
    let allowing = "\nallow:\n  - id: mine\n    shell: ['make *']\n";
    assert!(policy.contains("\nallow:\n"));
    fs::write(&path, policy.replacen("\nallow:\n", allowing, 1)).unwrap();
    let out = sb.accept_policy();
    assert!(text(&out).contains("re-pinned"), "{}", text(&out));
}

#[test]
fn the_layer_denies_without_a_re_pin() {
    let sb = installed();
    assert_eq!(bash(&sb, "make deploy prod").0, "defer");
    put(&sb, RULES);
    assert_denied(&sb, "make deploy prod", "managed:corp:policy:no-deploy");
    assert_eq!(bash(&sb, "make test").0, "allow");
    // Its folder is held though no rule of the person's policy names it.
    let folder = layer_file(&sb).parent().unwrap().to_path_buf();
    for command in [
        format!("rm -rf '{}'", folder.display()),
        format!("touch '{}/x'", folder.display()),
        format!("mv '{}' /tmp/x", folder.display()),
    ] {
        assert_denied(&sb, &command, "kernel-self");
    }
    // An update applies to the next call.
    put(&sb, &RULES.replace("deploy*", "ship*"));
    assert_denied(&sb, "make ship", "managed:corp:policy:no-deploy");
    assert_eq!(bash(&sb, "make deploy prod").0, "defer");
}

#[test]
fn nothing_personal_lifts_a_deny() {
    let Some((sb, alice)) = packs::trusting_alice() else {
        return;
    };
    let project = sb.project();
    put(&sb, RULES);
    person_allows_make(&sb);
    // A pack and a trusted repository that allow it.
    let allows = "version: 1\nallow:\n  - id: any\n    shell: ['make *']\n";
    let pack = sb.home.join("wide.yaml");
    fs::write(&pack, allows).unwrap();
    packs::sign(&alice, "openmoat-pack", &pack);
    let out = packs::install(&sb, &pack);
    let out = if out.status.code() == Some(OK) {
        out
    } else {
        sb.moat_approving(&["policy", "install", pack.to_str().unwrap()])
    };
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    fs::create_dir_all(project.join(".moat")).unwrap();
    fs::write(project.join(".moat/policy.yaml"), allows).unwrap();
    let out = sb.moat_approving(&["trust", &project.to_string_lossy()]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));

    assert_eq!(bash(&sb, "make docs").0, "allow");
    assert_denied(&sb, "make deploy prod", "managed:corp:policy:no-deploy");
    // The review stands over the same allow rules.
    let (verdict, reason) = bash(&sb, "make release");
    assert_eq!(verdict, "ask", "{reason}");
    // A person's approval of this very command.
    for args in [
        vec!["allow", "--last"],
        vec!["allow", "make deploy prod", "--always"],
        vec!["allow", "make deploy prod", "--session", "s1"],
    ] {
        sb.moat_approving(&args);
        assert_denied(&sb, "make deploy prod", "managed:corp:policy:no-deploy");
    }
}

#[test]
fn a_session_grant_answers_a_layer_review() {
    let sb = installed();
    put(&sb, RULES);
    let (verdict, reason) = bash(&sb, "make release");
    assert_eq!(verdict, "ask", "{reason}");
    assert!(reason.contains("managed:corp:policy:release"), "{reason}");
    let out = sb.moat_approving(&["allow", "--last"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(bash(&sb, "make release").0, "allow");
}

#[test]
fn beside_a_joined_team_both_apply() {
    let Some((sb, key)) = team_mode::team_key() else {
        return;
    };
    let bundle = team_mode::publish(&sb.home, "v1", 1, team_mode::RULES, &key);
    let out = team_mode::join(&sb, &bundle, &key);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    put(&sb, &RULES.replace("deploy*", "ship*"));
    assert_denied(&sb, "make deploy prod", "team:acme:policy:no-deploy");
    assert_denied(&sb, "make ship", "managed:corp:policy:no-deploy");
    let out = sb.moat_approving(&["team", "leave"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_denied(&sb, "make ship", "managed:corp:policy:no-deploy");
}

#[test]
fn it_survives_a_personal_reset() {
    let sb = installed();
    put(&sb, RULES);
    let layer = fs::read(layer_file(&sb)).unwrap();
    let out = sb.moat_as_person(&["uninstall"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("only they can remove it"),
        "{}",
        text(&out)
    );
    fs::remove_dir_all(sb.home.join(".moat")).unwrap();
    let out = sb.moat(&["init", "--yes"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(fs::read(layer_file(&sb)).unwrap(), layer);
    assert_denied(&sb, "make deploy prod", "managed:corp:policy:no-deploy");

    // Another state directory is under the same layer.
    let elsewhere = sb.home.join("elsewhere");
    let moved = |args: &[&str], stdin: Option<&str>| {
        output(sb.command().args(args).env("MOAT_HOME", &elsewhere), stdin)
    };
    let out = moved(&["init", "--yes"], None);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let call = crate::common::bash_payload("s1", &sb.project(), "make deploy prod");
    let (verdict, reason) = verdict_and_reason(&moved(
        &["guard", "--host", Host::ClaudeCode.id()],
        Some(&call),
    ));
    assert_eq!(verdict, "deny", "{reason}");
    assert!(reason.contains("managed:corp"), "{reason}");
}

/// Words of the refusal, and what is done to the layer's file.
type Damage = (&'static str, fn(&Path));

/// The ways a layer file that is there cannot be used.
fn damages() -> Vec<Damage> {
    fn rewrite(file: &Path, from: &str, to: &str) {
        let text = fs::read_to_string(file).unwrap();
        assert!(text.contains(from), "{text}");
        fs::write(file, text.replace(from, to)).unwrap();
    }
    let mut damages: Vec<Damage> = vec![
        ("mode 666", |f| set_mode(f, 0o666)),
        ("mode 775", |f| set_mode(f.parent().unwrap(), 0o775)),
        ("a link is not followed", |f| {
            let moved = f.with_file_name("moved");
            fs::rename(f, &moved).unwrap();
            symlink(moved, f).unwrap();
        }),
        ("not a real folder", |f| {
            let folder = f.parent().unwrap();
            let moved = folder.with_file_name("moved");
            fs::rename(folder, &moved).unwrap();
            symlink(moved, folder).unwrap();
        }),
        ("damaged", |f| fs::write(f, "{").unwrap()),
        ("damaged", |f| fs::write(f, "").unwrap()),
        ("update OpenMoat", |f| {
            rewrite(f, "\"version\":1", "\"version\":2");
        }),
        ("does not match the digest", |f| {
            rewrite(f, "make deploy", "make nothing");
        }),
    ];
    if !rustix::process::geteuid().is_root() {
        damages.push(("Permission denied", |f| set_mode(f, 0o000)));
    }
    damages
}

#[test]
fn a_bad_layer_denies_every_call() {
    for (why, damage) in damages() {
        let sb = installed();
        put(&sb, RULES);
        assert_eq!(bash(&sb, "ls").0, "allow");
        assert_ne!(todo(&sb).0, "deny");
        damage(&layer_file(&sb));
        // A long refusal is cut in its middle, so its cause is asked of a
        // command that prints it whole.
        assert_denied(&sb, "ls", "kernel-integrity");
        assert_denied(&sb, "ls", "openmoat managed status");
        // A tool no policy decides.
        let (verdict, reason) = todo(&sb);
        assert_eq!(verdict, "deny", "{why}: {reason}");
        assert!(reason.contains("kernel-integrity"), "{reason}");

        let check = sb.moat(&["policy", "check", "ls"]);
        assert!(text(&check).contains(why), "{why}: {}", text(&check));
        assert!(!text(&check).contains("managed remove"), "{}", text(&check));
    }
}

#[test]
fn run_does_not_start_under_a_bad_layer() {
    for (why, damage) in damages() {
        let sb = installed();
        put(&sb, RULES);
        damage(&layer_file(&sb));
        let run = output(
            sb.command().current_dir(sb.project()).args([
                "run",
                "--",
                "/bin/sh",
                "-c",
                "echo started",
            ]),
            None,
        );
        assert_eq!(run.status.code(), Some(USAGE), "{}", text(&run));
        assert!(text(&run).contains(why), "{why}: {}", text(&run));
        assert!(!text(&run).contains("\nstarted"), "{}", text(&run));
    }
}

/// A folder without the file, whoever may write it, is no layer.
#[test]
fn no_file_changes_nothing() {
    let sb = installed();
    let policy = || text(&sb.moat(&["policy", "compile", "--format", "json"]));
    let before = policy();
    let folder = layer_file(&sb).parent().unwrap().to_path_buf();
    fs::create_dir_all(&folder).unwrap();
    set_mode(&folder, 0o777);
    assert_eq!(policy(), before);
    assert_eq!(bash(&sb, "make deploy prod").0, "defer");
    assert_eq!(bash(&sb, "ls").0, "allow");
}

/// A layer that asks for `openmoat run` stands over a person's lower level,
/// for a call no policy decides too.
#[test]
fn a_personal_policy_does_not_lower_the_layers_level() {
    let sb = installed();
    person_adds(
        &sb,
        &format!(
            "require:\n  protection: hook-only\n  agents: {{ {}: hook-only }}\n",
            Host::ClaudeCode.id()
        ),
    );
    assert_eq!(bash(&sb, "ls").0, "allow");
    put(&sb, "version: 1\nrequire:\n  protection: openmoat-run\n");
    assert_denied(&sb, "ls", "protection-required");
    assert_denied(&sb, "ls", "this computer's administrator installed");
    let (verdict, reason) = todo(&sb);
    assert_eq!(verdict, "deny", "{reason}");
    assert!(reason.contains("protection-required"), "{reason}");
}

/// The sandbox settings in an agent's own files hold nothing of the layer, so
/// an update leaves them in date and the agent at its level.
#[test]
fn a_layer_update_does_not_lower_the_level() {
    let sb = installed();
    let level = || {
        let status = crate::common::json(&sb.moat(&["status", "--format", "json"]));
        let agents = status["agents"].as_array().unwrap().clone();
        let claude = agents
            .iter()
            .find(|a| a["host"] == Host::ClaudeCode.id())
            .unwrap();
        claude["level"].clone()
    };
    let before = level();
    if before != "hook-and-os-sandbox" {
        eprintln!("skipped: no sandbox for the agent here ({before})");
        return;
    }
    let requiring = |denied: &str| {
        format!(
            "version: 1\nrequire:\n  protection: hook-and-os-sandbox\n\
             deny:\n  - id: files\n    fs.read: ['~/{denied}/**']\n    fs.write: ['~/{denied}/**']\n"
        )
    };
    for denied in ["payroll", "contracts"] {
        put(&sb, &requiring(denied));
        assert_eq!(bash(&sb, "ls").0, "allow");
        assert_denied(
            &sb,
            &format!("cat ~/{denied}/x"),
            "managed:corp:policy:files",
        );
        assert_eq!(level(), before);
        let sync = sb.moat_as_person(&["sandbox", "sync"]);
        assert_eq!(sync.status.code(), Some(OK), "{}", text(&sync));
    }
}

#[test]
fn runs_sandbox_has_the_layers_denies_and_the_agents_own_does_not() {
    let sb = installed();
    put(
        &sb,
        "version: 1\ndeny:\n  - id: files\n    fs.read: ['${project}/payroll/**']\n",
    );
    let shown = output(
        sb.command()
            .current_dir(sb.project())
            .args(["sandbox", "show", "--format", "json"]),
        None,
    );
    let shown = crate::common::json(&shown);
    assert!(!shown["hosts"].to_string().contains("payroll"), "{shown}");
    let profile = shown["lightweight"]["seatbelt"]["profile"].to_string();
    assert!(
        profile.contains("deny managed:corp:policy:files"),
        "{profile}"
    );
}

fn managed_status(sb: &Sandbox) -> serde_json::Value {
    let out = sb.moat(&["managed", "status", "--format", "json"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    crate::common::json(&out)
}

/// It answers whatever the state of the person's own setup, none included.
#[test]
fn status_shows_the_layer_and_whether_its_signature_verifies() {
    let sb = Sandbox::bare(&[&dir_of(Host::ClaudeCode)]);
    assert_eq!(managed_status(&sb)["state"], "none");
    let keys = sb.home.join("keys");
    fs::create_dir_all(&keys).unwrap();
    let Some(key) = team_mode::keypair(&keys, "acme") else {
        return;
    };
    let bundle = team_mode::publish(&sb.home, "v7", 7, team_mode::RULES, &key);
    let read = |name: &str| fs::read_to_string(bundle.join(name)).unwrap();
    let (manifest, signature) = (read("openmoat-team.yaml"), read("openmoat-team.yaml.sig"));
    let signer = team_mode::signer(&key);
    write(&sb, &manifest, &signature, &signer, team_mode::RULES);

    let status = managed_status(&sb);
    assert_eq!(status["state"], "in-force", "{status}");
    let layer = &status["layer"];
    assert_eq!(layer["team"], "acme", "{status}");
    assert_eq!(layer["serial"], 7, "{status}");
    assert_eq!(layer["deny"], 1, "{status}");
    assert_eq!(layer["signer"], "security@acme.example", "{status}");
    if Path::new("/usr/bin/ssh-keygen").is_file() {
        assert_eq!(layer["signature_verifies"], true, "{status}");
        assert!(
            layer["fingerprint"].to_string().contains("SHA256:"),
            "{status}"
        );
        // Another serial under the old signature, as a hand edit leaves it.
        let edited = manifest.replace("serial: 7", "serial: 8");
        write(&sb, &edited, &signature, &signer, team_mode::RULES);
        let status = managed_status(&sb);
        assert_eq!(status["layer"]["signature_verifies"], false, "{status}");
    }

    fs::write(layer_file(&sb), "{").unwrap();
    let status = managed_status(&sb);
    assert_eq!(status["state"], "unusable", "{status}");
    assert!(
        status["problem"].to_string().contains("damaged"),
        "{status}"
    );
}

#[test]
fn status_and_doctor_have_a_line_for_the_layer() {
    let sb = installed();
    let shown = |command: &str| {
        let out = sb.moat(&[command]);
        (out.status.code(), text(&out).to_lowercase())
    };
    for command in ["status", "doctor"] {
        assert!(!shown(command).1.contains("managed policy"));
    }
    put(&sb, RULES);
    let healthy: Vec<_> = ["status", "doctor"]
        .into_iter()
        .map(|command| {
            let (code, said) = shown(command);
            assert!(said.contains("managed policy"), "{said}");
            assert!(said.contains("`corp` serial 3"), "{said}");
            code
        })
        .collect();
    fs::write(layer_file(&sb), "{").unwrap();
    for (command, before) in ["status", "doctor"].into_iter().zip(healthy) {
        let (code, said) = shown(command);
        assert!(said.contains("the file is damaged"), "{said}");
        assert!(said.contains("every agent call is denied"), "{said}");
        assert_eq!(code, Some(USAGE), "{before:?} {said}");
    }
}
