//! Which of two hooks answers a call, where the account has its own hook and
//! the computer's administrator installed one for every account (ADR-178 §6).
//!
//! The administrator's always decides: whatever could tell it to give way is
//! the account's to write. While it does, it holds the lock of a file in
//! `system-hook/` of the state directory, named by a hash of the agent,
//! session, call and event, and it writes its verdict there once the call is
//! recorded. The account's own hook works out its own decision, waits a moment
//! for that file and then for its lock, which the system lets go however the
//! other guard ends, and takes the file away:
//!
//! - A verdict: the call has its row, and an approval from another device was
//!   used by the hook that was held. This hook repeats a deny or a review, so
//!   that it holds if the other guard is stopped before the agent has its
//!   answer, and else gives no decision.
//! - None: it decides as if alone. The other guard ended first, or never ran
//!   (a policy from a server may have taken its file's place), or the call has
//!   no id (GitHub Copilot CLI documents none), or any error.
//!
//! The file is the account's to forge, so it never lifts a deny of this hook.

use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use openmoat_core::{Decision, Verdict};
use openmoat_hosts::{HookEvent, HookRequest, Host};

use super::Answer;
use super::plugin::stand_aside;
use crate::exit::Code;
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
/// More than the longest verdict; what a longer file holds is none.
const VERDICT_BYTES: u64 = 16;

/// This guard's part in a call that two hooks may decide.
pub(super) enum Turn {
    /// It decides, and has nobody to tell or to ask.
    Alone,
    /// The administrator's hook, holding the lock of the call's file.
    Administrators(File),
    /// The account's own beside it, with the file to look for.
    Beside {
        home: Home,
        host: Host,
        file: PathBuf,
    },
}

impl Turn {
    /// The part of `host`'s hook in the call of `payload`; none in one that
    /// `openmoat run` relayed.
    pub(super) fn of((host, by_run): (Host, bool), payload: &str, event: &HookEvent) -> Self {
        let turn = (!by_run).then(|| Self::beside(host, payload, event));
        turn.flatten().unwrap_or(Self::Alone)
    }

    fn beside(host: Host, payload: &str, event: &HookEvent) -> Option<Self> {
        let account = crate::home::is_account();
        if !account && !beside_an_administrators(host) {
            return None;
        }
        let home = Home::locate().ok().filter(|home| home.root().is_dir())?;
        let name = name(host, payload, event)?;
        let folder = home.root().join(DIR);
        let file = folder.join(&name);
        if !account {
            return Some(Self::Beside { home, host, file });
        }
        create_private_dir(&folder).ok()?;
        sweep(&folder);
        // Locked before it has the name the other looks for.
        let new = folder.join(format!("{name}.{}", std::process::id()));
        let marker = private_file_options().open(&new).ok()?;
        marker.try_lock().ok()?;
        fs::rename(new, file).ok()?;
        Some(Self::Administrators(marker))
    }

    /// Tell the other hook, if this is the administrator's, that the call is
    /// recorded and answered with `verdict`.
    pub(super) fn decided(self, verdict: Verdict) {
        if let Self::Administrators(mut marker) = self {
            let _ = marker.write_all(verdict.as_str().as_bytes());
        }
    }

    /// Answer the call as the administrator's hook did, if this one is beside
    /// it; `None` when this one is to record and answer `own`, its decision.
    pub(super) fn repeats(&self, request: &HookRequest, own: &Decision) -> Option<Code> {
        let theirs = self.theirs()?;
        if own.verdict == Verdict::Deny && theirs != Verdict::Deny {
            return None;
        }
        let host = request.host;
        if !matches!(theirs, Verdict::Deny | Verdict::Review) {
            return Some(stand_aside(host, &request.event));
        }
        let mut answer = host.answer(&request.event, own);
        if answer.verdict != theirs {
            answer = Decision::new(theirs);
            answer.reasons.push(REPEATED.to_owned());
        }
        let answered = super::answer_once(host, &Answer::For(request), &answer);
        Some(answered.unwrap_or(Code::Deny))
    }

    /// Have one of the two hooks do `work` for a call that already ran: this
    /// one, unless it is beside the administrator's and that one did.
    pub(super) fn once(self, host: Host, event: &HookEvent, work: impl FnOnce() -> Code) -> Code {
        if self.theirs().is_some() {
            return stand_aside(host, event);
        }
        let code = work();
        if code == Code::Ok {
            self.decided(Verdict::Defer);
        }
        code
    }

    /// What the administrator's hook answered, waited for.
    fn theirs(&self) -> Option<Verdict> {
        let Self::Beside { home, host, file } = self else {
            return None;
        };
        let theirs = verdict_in(file);
        note(home, *host, theirs.is_some());
        theirs
    }
}

/// What the account's own hook says where it holds a call that it would have
/// answered differently.
const REPEATED: &str = "the hook this computer's administrator installed holds this call; \
                        `openmoat show` has its reason";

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

/// The verdict in `file`, taken away so that one file answers one hook: waited
/// for until it is there, and then until the guard that holds it has written it
/// or ended. A lock that is never let go ends in this guard's own deadline deny.
fn verdict_in(file: &Path) -> Option<Verdict> {
    let started = Instant::now();
    let mut marker = loop {
        match File::open(file) {
            Ok(marker) => break marker,
            Err(_) if started.elapsed() >= WAIT => return None,
            Err(_) => std::thread::sleep(STEP),
        }
    };
    marker.lock_shared().ok()?;
    let mut word = String::new();
    let read = (&mut marker).take(VERDICT_BYTES).read_to_string(&mut word);
    fs::remove_file(file).ok()?;
    read.ok().and_then(|_| word.parse().ok())
}

/// Remove old files, looking at a few: calls the account has no hook of its
/// own for leave one each.
fn sweep(folder: &Path) {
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
