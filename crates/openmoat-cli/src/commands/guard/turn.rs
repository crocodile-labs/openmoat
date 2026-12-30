//! Which of two hooks decides a call, where the account has its own hook and
//! the computer's administrator installed one for every account (ADR-178 §6).
//!
//! The administrator's always decides: whatever could tell it to give way is
//! the account's to write. Before it does, it leaves an empty file in
//! `system-hook/` of the state directory, named by a hash of the agent,
//! session, call and event. The account's own hook waits a moment for that
//! file, takes it away and gives no decision, so that a call has one decision
//! and one row, and an approval from another device is used by the hook that
//! was held. Without the file it decides: a policy from a server may have
//! taken the administrator's file's place. So does a call without an id
//! (GitHub Copilot CLI documents none), and any error.
//!
//! A forged file silences the account's own hook only, which its owner could
//! as well remove.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use openmoat_hosts::{HookEvent, Host};

use crate::home::{Home, create_private_dir, private_file_options};
use crate::integrity::sha256_hex;
use crate::managed;

/// The state directory's folder of these files.
const DIR: &str = "system-hook";
/// How long the account's own hook waits. The agent starts both at once.
const WAIT: Duration = Duration::from_millis(250);
const STEP: Duration = Duration::from_millis(5);
/// A file nobody took is removed after this, some at a time.
const KEPT: Duration = Duration::from_hours(24);
const LOOKED_AT: usize = 32;

/// Whether the administrator's hook has the call in `payload`, so that this
/// one gives no decision; when this one is the administrator's, say so to the
/// other and decide.
pub(super) fn taken(host: Host, payload: &str, event: &HookEvent) -> bool {
    let account = crate::home::is_account();
    if !account && !beside_an_administrators(host) {
        return false;
    }
    let Some(home) = Home::locate().ok().filter(|home| home.root().is_dir()) else {
        return false;
    };
    let Some(name) = name(host, payload, event) else {
        return false;
    };
    let folder = home.root().join(DIR);
    let file = folder.join(name);
    if account {
        // One that cannot be left has both hooks decide.
        if create_private_dir(&folder).is_ok() {
            let _ = private_file_options().open(file);
            sweep(&folder);
        }
        return false;
    }
    let found = appears(&file);
    note(&home, host, found);
    found
}

/// Whether the administrator's hook of `host` is on this machine.
fn beside_an_administrators(host: Host) -> bool {
    managed::every_account_files()
        .into_iter()
        .filter(|(other, _)| *other == host)
        .any(|(_, file)| managed::runs_for_every_account(host, &file).unwrap_or(false))
}

/// The name of the file for the call in `payload`: a hash, so nothing of a
/// payload's reaches a path. `None` for an event without a call and a call
/// without an id.
fn name(host: Host, payload: &str, event: &HookEvent) -> Option<String> {
    let when = match event {
        HookEvent::PreToolUse | HookEvent::PreToolUseNoPrompt => "before",
        HookEvent::PostToolUse { .. } => "after",
        _ => return None,
    };
    let request = host.parse_request_as(payload, super::entry::event()).ok()?;
    let parts = (host.id(), request.session_id, request.call_id?, when);
    Some(sha256_hex(&serde_json::to_vec(&parts).ok()?))
}

/// Take `file` away once it is there; whether it came in time. Removing it is
/// the look, so one file answers one hook.
fn appears(file: &std::path::Path) -> bool {
    let started = Instant::now();
    loop {
        if fs::remove_file(file).is_ok() {
            return true;
        }
        if started.elapsed() >= WAIT {
            return false;
        }
        std::thread::sleep(STEP);
    }
}

/// Remove old files, looking at a few: calls the account has no hook of its
/// own for leave one each.
fn sweep(folder: &std::path::Path) {
    let now = SystemTime::now();
    for entry in fs::read_dir(folder).into_iter().flatten().take(LOOKED_AT) {
        let Ok(entry) = entry else { continue };
        let changed = entry.metadata().and_then(|meta| meta.modified());
        let age = changed.ok().and_then(|at| now.duration_since(at).ok());
        if age.is_some_and(|age| age > KEPT) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Where the account's own hook keeps that it waited for nothing.
fn missed_file(home: &Home, host: Host) -> PathBuf {
    home.root().join(DIR).join(format!("missed-{host}"))
}

/// Keep for `openmoat doctor` whether the administrator's hook last answered.
fn note(home: &Home, host: Host, found: bool) {
    let file = missed_file(home, host);
    if found {
        let _ = fs::remove_file(file);
    } else if create_private_dir(&home.root().join(DIR)).is_ok() {
        let _ = private_file_options().open(file);
    }
}

/// Whether the account's own hook last had to decide because the
/// administrator's did not say it would.
pub(crate) fn missed(home: &Home, host: Host) -> bool {
    missed_file(home, host).exists()
}
