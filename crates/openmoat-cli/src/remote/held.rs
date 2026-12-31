//! A call held for a remote answer, named at the machine by its request id:
//! `openmoat allow <call-id>`. The id is the one the Approvals page, the agent's
//! message and the approver's phone show ([`Request::code`], or all 32 hex
//! digits), so the person approves the call they read, not whichever review
//! came last. Only a request signed with this machine's approval key counts,
//! as for the listener and the Approvals page ([`super::pending`]).

use anyhow::{Context as _, Result, bail};
use openmoat_audit::Event;
use openmoat_core::Verdict;

use super::request::{CODE_LEN, Request};
use super::settings::Settings;
use super::store::{Store, plain_id};
use crate::proxy_session::Key;

/// Whether `text` reads as a held call's id: [`CODE_LEN`] to 32 lowercase
/// hex digits, as [`Request::code`] and the request id spell them.
pub fn is_call_id(text: &str) -> bool {
    (CODE_LEN..=32).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The held call `id` names in `store` at `now_ms`, and the channel it was
/// sent over. Refused, saying why: no channel (so no call is held under an
/// id), no signed request with that id, more than one it could be, one that
/// expired, or one already answered.
pub fn find(store: &Store, id: &str, now_ms: i64) -> Result<(Request, String)> {
    if !store.connected() {
        bail!(
            "no held call {id}: no approval channel is connected, so calls are not held under \
             an id; `openmoat allow --last` approves the newest review"
        );
    }
    let key = Key::load(&store.key_path())?;
    let settings = Settings::load(&store.settings_path(), &key)?;
    let mut matching: Vec<Request> = store
        .requests()?
        .into_iter()
        .flatten()
        .filter(|r| r.verified(&key) && plain_id(&r.id) && r.id.starts_with(id))
        .collect();
    let request = match matching.len() {
        0 => bail!(
            "no held call {id} on this machine: the id is unknown, or its request expired and \
             was removed; `openmoat` lists what waits for your approval"
        ),
        1 => matching.remove(0),
        _ => bail!(
            "{} held calls start with {id}; give more of its id (the Approvals page \
             shows all 32 digits)",
            matching.len()
        ),
    };
    let code = request.code();
    if request.expired(now_ms) {
        bail!(
            "held call {code} expired at {} unanswered, and the agent was told no; when the \
             agent tries again, approve its new id",
            crate::time::clock(request.expires_ms)
        );
    }
    if store.has_answer(&request.id) || store.used(&request.id) {
        bail!(
            "held call {code} was already answered over {}",
            settings.channel
        );
    }
    Ok((request, settings.channel))
}

/// The audit row of the call `request` holds: a `review` of the request's
/// agent session, in its working directory, for its rules, whose reason is
/// the gate's note naming the request ([`super::gate::names`]). The newest
/// such row, as a retry of the same call names the same request.
pub fn row(audit: &openmoat_audit::Store, request: &Request) -> Result<Event> {
    let rows = audit
        .since(request.created_ms, Some(&request.host))
        .context("reading the audit log")?;
    rows.into_iter()
        .rev()
        .find(|e| holds(e, request))
        .with_context(|| {
            format!(
                "held call {} has no review in the audit log to approve",
                request.code()
            )
        })
}

/// Whether `event` is a row of the call `request` holds.
fn holds(event: &Event, request: &Request) -> bool {
    event.verdict == Verdict::Review
        && event.host == request.host
        && event.session_id == request.session
        && event.cwd == request.cwd
        && request.rules.iter().all(|r| event.rules.contains(r))
        && event
            .reasons
            .iter()
            .any(|reason| super::gate::names(reason, request))
}
