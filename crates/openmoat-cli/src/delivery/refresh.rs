//! A Cloud sink's protocol version, raised when its Cloud reads a newer one
//! (ADR-173).
//!
//! The enrolment record keeps the version Cloud wrote at enrolment
//! (`cloud.enrolment.json`, `protocol`), and the sink writes every message
//! for it. Before a sink's run reads the record, while that version is
//! below this build's ([`CURRENT`]), it asks Cloud's discovery document
//! (`GET <api>/v1/discovery`, with no token) which version Cloud reads now,
//! and raises the record to the newest both sides read.
//!
//! - A run no person asked for asks at most every [`ASK_EVERY`]; a person's
//!   `audit deliver flush` or `inventory --deliver` asks at once.
//! - Raised only: never above [`CURRENT`], never across a major version,
//!   never lowered. A Cloud that answers an older version, no version, or
//!   nothing at all changes nothing.
//! - Never fails or holds up a delivery: what went wrong is in the outcome,
//!   and the run goes on with the version it had.
//! - The sink's `share:` still decides what is sent: a newer version adds
//!   only the fields of the groups a person accepted.

use std::path::Path;
use std::time::Duration;

use openmoat_protocol::{CURRENT, Version};
use openmoat_proxy::Endpoint;

use super::state::State;
use crate::cloud::Stored;

/// How often a run no person asked for asks Cloud, at most.
pub const ASK_EVERY: Duration = Duration::from_hours(24);

/// What one refresh did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The record is at this build's version already: nothing to ask.
    Current,
    /// Asked less than [`ASK_EVERY`] ago.
    NotDue,
    /// Asked; Cloud reads no newer version, or did not say which.
    Unchanged,
    /// The record was raised from `from` to `to`.
    Raised { from: Version, to: Version },
    /// Not asked, not read, or not kept, and why; nothing changed.
    Failed(String),
}

impl Outcome {
    /// Whether Cloud was asked, or the record read failed: the sink's state
    /// may have changed and is saved.
    #[must_use]
    pub fn asked(&self) -> bool {
        !matches!(self, Self::Current | Self::NotDue)
    }
}

/// The version a record at `recorded` is raised to when Cloud says it reads
/// `cloud`: the newest both sides read ([`Version::negotiate`]), when it is
/// newer than `recorded` and of the same major version; else `None`.
#[must_use]
pub fn raised(recorded: Version, cloud: Option<Version>) -> Option<Version> {
    let to = CURRENT.negotiate(cloud?).ok()?;
    (to.major == recorded.major && to > recorded).then_some(to)
}

fn millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

/// One refresh for a sink's `state` and a record at `recorded`, at `now_ms`:
/// ask with `ask` when due (always when `forced`, a person's request), and
/// say what the record becomes. `ask` answers the version Cloud reads, `None`
/// when its document names none. Writes only `state.protocol_asked_ms`.
pub fn step(
    state: &mut State,
    recorded: Version,
    now_ms: i64,
    forced: bool,
    ask: impl FnOnce() -> Result<Option<Version>, String>,
) -> Outcome {
    if recorded >= CURRENT {
        return Outcome::Current;
    }
    let recent = state
        .protocol_asked_ms
        .is_some_and(|asked| now_ms.saturating_sub(asked) < millis(ASK_EVERY));
    if !forced && recent {
        return Outcome::NotDue;
    }
    // Kept for a failure too: a Cloud that does not answer is asked again
    // tomorrow, not on every run.
    state.protocol_asked_ms = Some(now_ms);
    match ask() {
        Err(why) => Outcome::Failed(why),
        Ok(cloud) => match raised(recorded, cloud) {
            Some(to) => Outcome::Raised { from: recorded, to },
            None => Outcome::Unchanged,
        },
    }
}

/// [`step`] for the Cloud sink whose enrolment is kept in `dir` and whose
/// API is `api`: reads the record, asks Cloud's discovery document, and
/// writes the record back when raised. Never fails: what went wrong is in
/// the outcome, and the record is as it was.
pub fn refresh(
    state: &mut State,
    dir: &Path,
    api: &Endpoint,
    now_ms: i64,
    forced: bool,
) -> Outcome {
    let mut record = match Stored::record(dir) {
        Ok(Some(record)) => record,
        Ok(None) => return Outcome::Failed("this machine holds no Cloud enrolment".to_owned()),
        Err(e) => return Outcome::Failed(format!("{e:#}")),
    };
    let outcome = step(state, record.protocol, now_ms, forced, || {
        crate::cloud::discovery::fetch(api).map(|found| found.protocol)
    });
    if let Outcome::Raised { to, .. } = outcome {
        record.protocol = to;
        if let Err(e) = record.save(dir) {
            return Outcome::Failed(format!("{e:#}"));
        }
    }
    outcome
}

#[cfg(test)]
mod tests;
