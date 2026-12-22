//! A Cloud sink's inventory (ADR-172 decision 7): which agents the machine
//! has and how each is protected, as one `InventorySnapshot` sent to
//! `<cloud>/v1/inventory`, only by a sink that says `inventory: true`.
//!
//! - A run no person asked for collects at most every
//!   [`COLLECT_EVERY`](super::state::COLLECT_EVERY), and
//!   sends when the snapshot changed (its digest, [`digest`]) or Cloud last
//!   accepted it more than [`RESEND_EVERY`] ago. A person's request
//!   (`audit deliver flush`, `inventory --deliver`, the end of `cloud enrol`)
//!   collects and sends at once.
//! - Its answers move its own fields of the sink's state, never the
//!   decisions': `408`, `429` and `5xx` back off as decisions do (and as
//!   `Retry-After` asks); `413` sends the snapshot again without its config
//!   files, and when that is too large as well, waits for a changed
//!   inventory; `401` pauses the sink, as for decisions, since the token is
//!   what Cloud refused; any other refusal waits [`INVENTORY_REFUSED_WAIT`].
//!   So an inventory Cloud does not take never holds up a decision.
//! - It is written for the version Cloud reads, which a person's request
//!   first asks Cloud for (ADR-173, `refresh.rs`), so an upgraded Cloud gets
//!   the newer version's fields at once.

use anyhow::Result;
use openmoat_protocol::inventory::InventorySnapshot;

use super::send::{Sent, UNAUTHORIZED, http_error};
use super::state::{INVENTORY_REFUSED_WAIT, RESEND_EVERY, State, backoff};
use super::{Config, LOCK_FILE, Ready};
use crate::home::{self, Home};
use crate::integrity::sha256_hex;

/// What one inventory step did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Collected too recently, or waiting after a failure.
    NotDue,
    /// Collected, and the same as what Cloud has.
    Unchanged,
    /// Cloud accepted it; `slim` when only without its config files.
    Sent { slim: bool },
    /// Not sent, and why.
    Failed(String),
}

/// SHA-256 of `snapshot` as written, but with its `generated_ms` at 0: the
/// same inventory read at another time has the same digest.
pub fn digest(snapshot: &InventorySnapshot) -> Result<String> {
    let mut timeless = snapshot.clone();
    timeless.generated_ms = 0;
    // The log's sizes grow with every call: counting them would resend the
    // inventory every ten minutes while agents work, though nothing installed
    // changed. The daily resend carries them; whether the log still holds its
    // checkpoint stays in, as that is a change worth sending at once.
    timeless.audit.events = None;
    timeless.audit.checkpoint_size = None;
    Ok(sha256_hex(&serde_json::to_vec(&timeless)?))
}

fn millis(duration: std::time::Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

/// One step for a sink's `state` at `now_ms`: collect with `collect` when
/// due (always when `forced`, a person's request), and send with `send`
/// when the snapshot changed or is a day old (always when `forced`).
/// `jitter` (0 to 1) spreads machines that failed together. Never fails:
/// what went wrong is in the outcome and in `state.inventory`.
pub fn step(
    state: &mut State,
    now_ms: i64,
    forced: bool,
    jitter: f64,
    collect: impl FnOnce() -> Result<InventorySnapshot>,
    mut send: impl FnMut(&InventorySnapshot) -> Result<Sent>,
) -> Outcome {
    if !forced && now_ms < state.inventory.due_ms() {
        return Outcome::NotDue;
    }
    let (mut snapshot, digest) = match collect().and_then(|s| digest(&s).map(|d| (s, d))) {
        Ok(found) => found,
        Err(e) => return failed(state, format!("{e:#}"), None, now_ms, jitter),
    };
    let inventory = &mut state.inventory;
    inventory.checked_ms = Some(now_ms);
    let same = inventory.sent_digest.as_deref() == Some(digest.as_str());
    let fresh = inventory
        .sent_ms
        .is_some_and(|sent| now_ms.saturating_sub(sent) < millis(RESEND_EVERY));
    let too_large = inventory.too_large_digest.as_deref() == Some(digest.as_str());
    if !forced && ((same && fresh) || too_large) {
        return Outcome::Unchanged;
    }
    let mut slim = false;
    loop {
        let answer = match send(&snapshot) {
            Ok(answer) => answer,
            Err(e) => return failed(state, format!("{e:#}"), None, now_ms, jitter),
        };
        match answer {
            Sent::Accepted | Sent::Partial(_) => {
                state.inventory = super::state::InventoryState {
                    checked_ms: Some(now_ms),
                    sent_ms: Some(now_ms),
                    sent_digest: Some(digest),
                    ..Default::default()
                };
                return Outcome::Sent { slim };
            }
            Sent::TooLarge if !slim => {
                for agent in &mut snapshot.agents {
                    agent.configs.clear();
                }
                slim = true;
            }
            Sent::TooLarge => {
                let why = http_error(413);
                state.inventory.too_large_digest = Some(digest);
                state.inventory.last_error = Some(why.clone());
                return Outcome::Failed(why);
            }
            Sent::Retry { why, retry_after_s } => {
                return failed(state, why, retry_after_s, now_ms, jitter);
            }
            Sent::Refused { why } if why == http_error(UNAUTHORIZED) => {
                state.pause(why.clone(), now_ms, jitter);
                state.inventory.last_error = Some(why.clone());
                return Outcome::Failed(why);
            }
            Sent::Refused { why } => {
                let inventory = &mut state.inventory;
                inventory.failures = inventory.failures.saturating_add(1);
                inventory.next_attempt_ms = now_ms.saturating_add(millis(INVENTORY_REFUSED_WAIT));
                inventory.last_error = Some(why.clone());
                return Outcome::Failed(why);
            }
        }
    }
}

/// A failure that may pass: back off as decisions do, in the inventory's
/// own fields.
fn failed(
    state: &mut State,
    why: String,
    retry_after_s: Option<u64>,
    now_ms: i64,
    jitter: f64,
) -> Outcome {
    let inventory = &mut state.inventory;
    inventory.failures = inventory.failures.saturating_add(1);
    let wait = backoff(inventory.failures, retry_after_s, jitter);
    inventory.next_attempt_ms = now_ms.saturating_add(millis(wait));
    inventory.last_error = Some(why.clone());
    Outcome::Failed(why)
}

/// Whether `sink` sends Cloud the inventory.
pub fn sends(sink: &super::Sink) -> bool {
    sink.inventory && sink.cloud.is_some()
}

/// Collect and send each Cloud sink's inventory now, as a person asked
/// (`inventory --deliver`, the end of `cloud enrol`), under the lock a
/// delivery run holds, so no run's state is written over: each sink's id
/// and what came of it. `None` when a run holds the lock.
pub fn send_now(home: &Home, config: &Config) -> Result<Option<Vec<(String, Outcome)>>> {
    let dir = home.delivery_dir();
    home::create_private_dir(&dir)?;
    let file = home::private_lock_options().open(dir.join(LOCK_FILE))?;
    match file.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
        Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    let user_home = home::user_home()?.to_string_lossy().into_owned();
    let origin = openmoat_audit::delivery::Origin {
        machine: &config.machine,
        version: env!("CARGO_PKG_VERSION"),
    };
    let mut done = Vec::new();
    for sink in config.sinks.iter().filter(|s| sends(s)) {
        let path = State::path(home, &sink.id);
        let mut state = State::load(&path)?;
        let now = crate::time::now_ms();
        // A person asked: Cloud is asked at once which version it reads
        // (ADR-173), before the record is read.
        if let Some(cloud) = &sink.cloud {
            super::refresh::refresh(&mut state, &cloud.delivery_dir, &sink.endpoint, now, true);
        }
        let outcome = match Ready::new(sink, &user_home) {
            Ok(ready) => step(
                &mut state,
                now,
                true,
                super::flush::jitter(),
                || ready.cloud_snapshot(sink, now),
                |snapshot| ready.send_snapshot(sink, origin, snapshot, now),
            ),
            Err(e) => Outcome::Failed(format!("{e:#}")),
        };
        state.save(&path)?;
        done.push((sink.id.clone(), outcome));
    }
    drop(file);
    Ok(Some(done))
}

#[cfg(test)]
mod tests;
