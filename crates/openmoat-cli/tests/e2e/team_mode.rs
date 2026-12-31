//! Team mode (ADR-119): a signed team bundle joined, updated and left by a
//! person, its layer deciding the guard's calls, and `openmoat inventory`
//! with `--check` and `--format ocsf`. Keys are made by `ssh-keygen` at run
//! time in the test's home: no key is committed.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sha2::{Digest as _, Sha256};

use crate::common::{FAILED, OK, Sandbox, USAGE, host_fixture, json, output, text};
use crate::hosts::{dir_of, mcp_user_file};
use openmoat_hosts::Host;

pub(crate) const NAMESPACE: &str = "openmoat-team-bundle";

pub(crate) const RULES: &str = "version: 1\n\
    deny:\n  - id: no-deploy\n    shell: ['make deploy*']\n";

pub(crate) const MORE_RULES: &str = "version: 1\n\
    deny:\n  - id: no-deploy\n    shell: ['make deploy*']\n\
    review:\n  - id: release\n    shell: ['make release*']\n";

/// A fresh ed25519 key pair `<dir>/<name>`, or `None` where `ssh-keygen` is
/// missing (CI runners have it).
pub(crate) fn keypair(dir: &Path, name: &str) -> Option<PathBuf> {
    let key = dir.join(name);
    let status = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", name, "-f"])
        .arg(&key)
        .stdin(Stdio::null())
        .status();
    match status {
        Ok(status) => {
            assert!(status.success());
            Some(key)
        }
        Err(error) => {
            eprintln!("skipped: ssh-keygen cannot run ({error})");
            None
        }
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

/// A bundle folder `<parent>/<name>` holding `rules` at `serial`, its
/// manifest signed by `key` in `namespace`.
pub(crate) fn publish(parent: &Path, name: &str, serial: u64, rules: &str, key: &Path) -> PathBuf {
    publish_in(parent, name, serial, rules, key, NAMESPACE)
}

fn publish_in(
    parent: &Path,
    name: &str,
    serial: u64,
    rules: &str,
    key: &Path,
    namespace: &str,
) -> PathBuf {
    let folder = parent.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("policy.yaml"), rules).unwrap();
    let manifest = folder.join("openmoat-team.yaml");
    std::fs::write(
        &manifest,
        format!(
            "format: openmoat-team-bundle-v1\nname: acme\nserial: {serial}\n\
             policy: {{ path: policy.yaml, sha256: {} }}\n\
             settings:\n  hooks.foreign: hold\n",
            hex(rules.as_bytes())
        ),
    )
    .unwrap();
    sign(&folder, key, namespace);
    folder
}

/// Sign the manifest in `folder` as it is now.
pub(crate) fn sign(folder: &Path, key: &Path, namespace: &str) {
    let manifest = folder.join("openmoat-team.yaml");
    let _ = std::fs::remove_file(folder.join("openmoat-team.yaml.sig"));
    let status = Command::new("ssh-keygen")
        .args(["-Y", "sign", "-n", namespace, "-f"])
        .arg(key)
        .arg(&manifest)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
}

/// The allowed-signers entry a team publishes for `key`.
pub(crate) fn signer(key: &Path) -> String {
    let public = std::fs::read_to_string(key.with_extension("pub")).unwrap();
    format!("security@acme.example {}", public.trim())
}

/// An installed sandbox and the team's key; `None` without ssh-keygen.
pub(crate) fn team_key() -> Option<(Sandbox, PathBuf)> {
    let sb = Sandbox::installed(&[&dir_of(Host::ClaudeCode)]);
    let keys = sb.home.join("keys");
    std::fs::create_dir_all(&keys).unwrap();
    let key = keypair(&keys, "acme")?;
    Some((sb, key))
}

pub(crate) fn join(sb: &Sandbox, folder: &Path, key: &Path) -> std::process::Output {
    sb.moat_as_person(&[
        "team",
        "join",
        folder.to_str().unwrap(),
        "--signer",
        &signer(key),
    ])
}

/// [`join`] by a person who answers `y`: a bundle's `require:` is a change the
/// never-widen check does not rank, so it asks.
fn join_approving(sb: &Sandbox, folder: &Path, key: &Path) {
    let folder = folder.to_str().unwrap();
    let out = sb.moat_approving(&["team", "join", folder, "--signer", &signer(key)]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
}

#[test]
fn a_joined_bundle_narrows_the_guard_and_is_pinned() {
    let Some((sb, key)) = team_key() else {
        return;
    };
    let project = sb.project();
    assert_eq!(sb.guard_bash("s1", &project, "make deploy prod").0, "defer");
    let folder = publish(&sb.home, "bundle", 1, RULES, &key);
    let out = join(&sb, &folder, &key);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("signed by security@acme.example"),
        "{}",
        text(&out)
    );

    let (verdict, reason) = sb.guard_bash("s1", &project, "make deploy prod");
    assert_eq!(verdict, "deny", "{reason}");
    assert!(reason.contains("team:acme:policy:no-deploy"), "{reason}");

    let check = sb.moat(&["inventory", "--check", folder.to_str().unwrap()]);
    assert_eq!(check.status.code(), Some(OK), "{}", text(&check));
    let events = json(&sb.moat(&["inventory", "--format", "ocsf"]));
    let machine = events
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["class_uid"] == 5002)
        .unwrap();
    assert_eq!(
        machine["unmapped"]["openmoat"]["policy"]["team"]["name"],
        "acme"
    );

    // The installed copy is pinned: a change to it is drift, and drift denies.
    let installed = sb.home.join(".moat/team/rules/policy.yaml");
    std::fs::write(&installed, "version: 1\n").unwrap();
    let (verdict, reason) = sb.guard_bash("s1", &project, "make deploy prod");
    assert_eq!(verdict, "deny", "{reason}");
    assert!(reason.contains("kernel-integrity"), "{reason}");
}

#[test]
fn a_bundle_not_signed_by_the_team_key_is_refused() {
    let Some((sb, key)) = team_key() else {
        return;
    };
    let mallory = keypair(&sb.home.join("keys"), "mallory").unwrap();
    let forged = publish(&sb.home, "forged", 1, RULES, &mallory);
    let out = join(&sb, &forged, &key);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(text(&out).contains("does not verify"), "{}", text(&out));
    assert!(!sb.home.join(".moat/team.json").exists());

    // The team's key, but a pack's namespace.
    let pack_signed = publish_in(&sb.home, "pack", 1, RULES, &key, "openmoat-pack");
    let out = join(&sb, &pack_signed, &key);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(!sb.home.join(".moat/team.json").exists());

    // Changed after signing.
    let changed = publish(&sb.home, "changed", 1, RULES, &key);
    std::fs::write(changed.join("policy.yaml"), "version: 1\n").unwrap();
    let out = join(&sb, &changed, &key);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(!sb.home.join(".moat/team.json").exists());

    // Not a person at a terminal.
    let good = publish(&sb.home, "good", 1, RULES, &key);
    let scripted = sb.moat(&[
        "team",
        "join",
        good.to_str().unwrap(),
        "--signer",
        &signer(&key),
    ]);
    assert_eq!(scripted.status.code(), Some(USAGE), "{}", text(&scripted));
    assert!(
        text(&scripted).contains("must be run by a person"),
        "{}",
        text(&scripted)
    );
    assert!(!sb.home.join(".moat/team.json").exists());
}

#[test]
fn updates_refuse_a_replay_and_wait_for_a_person_to_widen() {
    let Some((sb, key)) = team_key() else {
        return;
    };
    let project = sb.project();
    let v1 = publish(&sb.home, "v1", 1, RULES, &key);
    let out = join(&sb, &v1, &key);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));

    // A newer bundle that only narrows installs at once.
    let v2 = publish(&sb.home, "v2", 2, MORE_RULES, &key);
    let out = sb.moat_as_person(&["team", "update", v2.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let (verdict, reason) = sb.guard_bash("s1", &project, "make release");
    // Claude Code's answer for a review.
    assert_eq!(verdict, "ask", "{reason}");
    assert!(reason.contains("team:acme:policy:release"), "{reason}");

    // The older bundle cannot be put back.
    let out = sb.moat_as_person(&["team", "update", v1.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(text(&out).contains("not above"), "{}", text(&out));

    // A newer bundle that drops a rule widens: drift until a person accepts.
    let v3 = publish(&sb.home, "v3", 3, RULES, &key);
    let check = sb.moat(&["inventory", "--check", v3.to_str().unwrap()]);
    assert_eq!(check.status.code(), Some(FAILED), "{}", text(&check));
    assert!(
        text(&check).contains("serial 3 is published"),
        "{}",
        text(&check)
    );
    let declined = sb.moat_as_person(&["team", "update", v3.to_str().unwrap()]);
    assert_eq!(declined.status.code(), Some(USAGE), "{}", text(&declined));
    assert_eq!(sb.guard_bash("s1", &project, "make release").0, "ask");
    let accepted = sb.moat_approving(&["team", "update", v3.to_str().unwrap()]);
    assert_eq!(accepted.status.code(), Some(OK), "{}", text(&accepted));
    assert_eq!(sb.guard_bash("s1", &project, "make release").0, "defer");
    let check = sb.moat(&["inventory", "--check", v3.to_str().unwrap()]);
    assert_eq!(check.status.code(), Some(OK), "{}", text(&check));

    // Leaving asks, and takes the layer away.
    let left = sb.moat_approving(&["team", "leave"]);
    assert_eq!(left.status.code(), Some(OK), "{}", text(&left));
    assert_eq!(sb.guard_bash("s1", &project, "make deploy prod").0, "defer");
    let check = sb.moat(&["inventory", "--check", v3.to_str().unwrap()]);
    assert_eq!(check.status.code(), Some(FAILED), "{}", text(&check));
}

/// A bundle that requires `openmoat run`'s full boundary: a machine where part
/// of it does not hold is drift, one line per part.
#[test]
fn a_machine_below_the_bundles_run_boundary_is_drift() {
    let Some((sb, key)) = team_key() else {
        return;
    };
    let rules = format!("{RULES}require:\n  run: full-boundary\n");
    let folder = publish(&sb.home, "bundle", 1, &rules, &key);
    join_approving(&sb, &folder, &key);
    let servers = r#"{"mcpServers": {"gh": {"command": "npx", "args": ["-y", "gh-server"]}}}"#;
    std::fs::write(mcp_user_file(&sb, Host::ClaudeCode), servers).unwrap();

    let check = sb.moat(&[
        "inventory",
        "--check",
        folder.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(check.status.code(), Some(FAILED), "{}", text(&check));
    let report = json(&check);
    let boundary: Vec<&str> = report["drift"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["check"] == "run-boundary")
        .filter_map(|d| d["detail"].as_str())
        .collect();
    assert!(
        boundary
            .iter()
            .any(|d| d.contains("MCP server not protected") && d.contains("`gh`")),
        "{report}"
    );
}

/// A hook-only agent confined by its shim, under a bundle that requires an OS
/// sandbox: `inventory --check` and `status` count it as met, from the pinned
/// shim and not this shell's `PATH`, while a call from outside a run is still
/// denied. Without the shim, or with a changed one, it is drift.
#[cfg(unix)]
#[test]
fn an_agent_its_shim_confines_is_no_drift_and_its_other_starts_are_denied() {
    let host = Host::GeminiCli;
    let openmoat_hosts::RunFacts::Known { program, .. } = host.spec().run else {
        panic!("{host:?} has an `openmoat run` command")
    };
    let sb = Sandbox::installed(&[&dir_of(host)]);
    let keys = sb.home.join("keys");
    std::fs::create_dir_all(&keys).unwrap();
    let Some(key) = keypair(&keys, "acme") else {
        return;
    };
    let rules = format!("{RULES}require:\n  protection: hook-and-os-sandbox\n");
    let folder = publish(&sb.home, "bundle", 1, &rules, &key);
    join_approving(&sb, &folder, &key);
    let check = || sb.moat(&["inventory", "--check", folder.to_str().unwrap()]);
    let before = check();
    assert_eq!(before.status.code(), Some(FAILED), "{}", text(&before));
    assert!(
        text(&before).contains("required-level"),
        "{}",
        text(&before)
    );

    let bin = sb.home.join("tools");
    std::fs::create_dir_all(&bin).unwrap();
    let agent = bin.join(program);
    std::fs::write(&agent, "#!/bin/sh\necho 0.40.0\n").unwrap();
    let runnable = <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o755);
    std::fs::set_permissions(&agent, runnable).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    let confined = output(
        sb.command()
            .args(["confine", host.id()])
            .env("PATH", format!("{}:{path}", bin.display()))
            .env("SHELL", "/bin/zsh")
            .env("MOAT_ASSUME_TTY", "1"),
        None,
    );
    if text(&confined).contains("cannot be confined here") {
        return;
    }
    assert_eq!(confined.status.code(), Some(OK), "{}", text(&confined));

    // The check's `PATH` holds neither the shim nor the agent.
    let after = check();
    assert_eq!(after.status.code(), Some(OK), "{}", text(&after));
    let status = text(&sb.moat(&["status"]));
    assert!(
        status.contains("met when it starts through its shim"),
        "{status}"
    );
    let row = crate::hosts::row(host.id());
    let call = sb.guard(row.hook, &host_fixture(host, "write_todos.json"));
    assert_eq!(
        crate::hosts::verdict(&row, &call),
        "deny",
        "{}",
        text(&call)
    );
    crate::hosts::assert_reason(&row, &call, "protection-required", "outside its shim");

    std::fs::write(sb.home.join(".moat/bin").join(program), "#!/bin/sh\n").unwrap();
    let changed = check();
    assert_eq!(changed.status.code(), Some(FAILED), "{}", text(&changed));
    assert!(
        text(&changed).contains("required-level"),
        "{}",
        text(&changed)
    );
}
