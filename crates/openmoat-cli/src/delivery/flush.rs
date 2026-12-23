//! A delivery run: each sink that is due gets the events after its cursor,
//! in batches, until it has them all, fails, or the run's time is up
//! (ADR-081).
//!
//! The audit log is the queue. A sink that falls more than `max_backlog`
//! events behind skips the oldest down to nine tenths of it; the skip is
//! recorded in the audit log as an event of its own (rule
//! [`AUDIT_DELIVERY_OVERFLOW`]) and sent to the sink as a gap with its next request,
//! so nothing is left out unseen. The skipped events stay in the local log.
//!
//! Each event is trimmed before it is sent (`delivery::pack`). A sink that
//! still answers `413` gets half as many events per request; one event alone
//! that gets `413` is skipped the same way (rule [`AUDIT_DELIVERY_TOO_LARGE`]), so one
//! event never pauses a sink.
//!
//! An OTLP collector that accepts a request but rejects some of its records
//! (`partial_success`) must not be sent them again: the cursor moves on, and
//! the loss is recorded (rule [`AUDIT_DELIVERY_PARTIAL`]) and sent as a gap.

use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use openmoat_audit::delivery::{self, Delivered, Gap, GapReason, Origin};
use openmoat_audit::{EventId, KnownSecrets, NewEvent, Store};
use openmoat_core::rule_id::{
    AUDIT_DELIVERY_OVERFLOW, AUDIT_DELIVERY_PARTIAL, AUDIT_DELIVERY_TOO_LARGE,
};
use openmoat_core::{Decision, Verdict};

use super::cloud_inventory;
use super::config::{Config, Sink, Start};
use super::refresh;
use super::send::{Ready, Sent};
use super::state::State;
use crate::home::Home;
use crate::time;

/// The most characters of a collector's own message kept.
const MAX_MESSAGE_CHARS: usize = 300;
/// Host id of the events delivery itself records.
pub const DELIVERY_HOST: &str = "audit-delivery";

/// The most events read for one request; `batch_bytes` may take fewer.
const BATCH_EVENTS: usize = 500;

/// What one sink's part of a run did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SinkRun {
    pub sink: String,
    /// Events the sink accepted in this run.
    pub delivered: u64,
    /// Events skipped in this run.
    pub skipped: u64,
    /// Why it stopped early, if it did.
    pub stopped: Option<String>,
    /// Not due: waiting after a failure, or paused.
    pub waiting: bool,
}

/// Run every sink of `config` that is due (all of them when `forced`, a
/// person's `flush`) until done or `budget` is spent. A paused sink is due
/// again once its hour is over; one try, and a refusal pauses it again.
pub fn run(
    home: &Home,
    config: &Config,
    accepted_ms: i64,
    forced: bool,
    budget: Duration,
) -> Result<Vec<SinkRun>> {
    let started = Instant::now();
    let store = crate::audit_key::open_existing(home)?;
    let user_home = crate::home::user_home()?.to_string_lossy().into_owned();
    // Fail closed: without the policy's secrets the bodies cannot be masked.
    let policy = home.load_policy()?;
    let mut runs = Vec::new();
    for sink in &config.sinks {
        let path = State::path(home, &sink.id);
        let mut state = State::load(&path)?;
        let mut run = SinkRun {
            sink: sink.id.clone(),
            ..SinkRun::default()
        };
        if !may_try(&mut state, time::now_ms(), forced) {
            run.waiting = true;
            runs.push(run);
            continue;
        }
        // Before the record is read: a Cloud upgraded since enrolment is
        // written for at once (ADR-173). Never fails the run.
        if let Some(cloud) = &sink.cloud
            && refresh::refresh(
                &mut state,
                &cloud.delivery_dir,
                &sink.endpoint,
                time::now_ms(),
                forced,
            )
            .asked()
        {
            state.save(&path)?;
        }
        let ready = match Ready::new(sink, &user_home) {
            Ok(ready) => ready,
            Err(e) => {
                state.failed(format!("{e:#}"), None, time::now_ms(), jitter());
                state.save(&path)?;
                run.stopped.clone_from(&state.last_error);
                runs.push(run);
                continue;
            }
        };
        let policy_values = crate::secrets::known_values(&policy.secrets, &user_home);
        let known = KnownSecrets::new(
            policy_values
                .iter()
                .map(|v| v.as_str())
                .chain(ready.values()),
        )?;
        let sink_run = Sinking {
            store: &store,
            config,
            sink,
            known: &known,
        };
        if state.cursor.is_none() {
            state.cursor = Some(start(&store, config.start, accepted_ms)?);
        }
        let origin = Origin {
            machine: &config.machine,
            version: env!("CARGO_PKG_VERSION"),
        };
        sink_run.drain(
            &mut state,
            &mut run,
            &path,
            || started.elapsed() < budget,
            |records, gaps, now| ready.send(sink, origin, records, gaps, now),
        )?;
        // The inventory goes after the decisions, on its own schedule, and
        // only while Cloud takes the sink's requests: a sink that failed in
        // this run, waits after a failure or is paused sends none (ADR-172).
        let now = time::now_ms();
        if cloud_inventory::sends(sink)
            && run.stopped.is_none()
            && state.paused.is_none()
            && (forced || state.due(now))
            && started.elapsed() < budget
        {
            cloud_inventory::step(
                &mut state,
                now,
                forced,
                jitter(),
                || ready.cloud_snapshot(sink, now),
                |snapshot| ready.send_snapshot(sink, origin, snapshot, now),
            );
            state.save(&path)?;
        }
        runs.push(run);
    }
    Ok(runs)
}

/// Whether this run tries the sink of `state` now: a person's `flush`
/// (`forced`) always does, and lifts a pause; a run no person asked for only
/// once the sink's wait is over. A paused sink keeps its reason until a
/// request is accepted, so `status` still shows it while the try is going.
fn may_try(state: &mut State, now_ms: i64, forced: bool) -> bool {
    if forced {
        state.paused = None;
        return true;
    }
    state.due(now_ms)
}

/// Where a new sink starts: before the first event, or at the last event
/// recorded before the configuration was accepted.
fn start(store: &Store, start: Start, accepted_ms: i64) -> Result<EventId> {
    Ok(match start {
        Start::All => EventId(0),
        Start::New => store.last_before(accepted_ms)?.unwrap_or(EventId(0)),
    })
}

struct Sinking<'a> {
    store: &'a Store,
    config: &'a Config,
    sink: &'a Sink,
    known: &'a KnownSecrets,
}

impl Sinking<'_> {
    /// Send batch after batch with `send` while `go_on` says so, saving the
    /// state after each answer.
    fn drain(
        &self,
        state: &mut State,
        run: &mut SinkRun,
        path: &std::path::Path,
        go_on: impl Fn() -> bool,
        send: impl Fn(&[Delivered], &[Gap], i64) -> Result<Sent>,
    ) -> Result<()> {
        // Halved after each `413`, for the rest of this run.
        let mut batch_events = BATCH_EVENTS;
        while go_on() {
            run.skipped += self.overflow(state)?;
            state.save(path)?;
            let cursor = state.cursor.unwrap_or(EventId(0));
            let events = self.store.export_after(cursor, batch_events)?;
            if events.is_empty() && state.gaps.is_empty() {
                return Ok(());
            }
            let records = delivery::pack(&events, self.known, self.config.batch_bytes)?;
            let now = time::now_ms();
            match send(&records, &state.gaps, now)? {
                Sent::Accepted => {
                    let count = u64::try_from(records.len()).unwrap_or(u64::MAX);
                    state.accepted(records.last().map(|r| r.id), count, now);
                    run.delivered += count;
                    state.save(path)?;
                }
                Sent::Partial(rejected) => {
                    // The collector's count, at most what the request held.
                    let in_request =
                        u64::try_from(records.len() + state.gaps.len()).unwrap_or(u64::MAX);
                    let lost = rejected.count.min(in_request);
                    let count = u64::try_from(records.len()).unwrap_or(u64::MAX);
                    let kept = count.saturating_sub(lost);
                    state.accepted(records.last().map(|r| r.id), kept, now);
                    run.delivered += kept;
                    run.skipped += self.rejected(state, &records, lost, &rejected.message, now)?;
                    state.save(path)?;
                }
                Sent::TooLarge => match records.as_slice() {
                    // Only the gaps went, a few hundred bytes: the sink's
                    // limit may be a passing one.
                    [] => {
                        state.failed("HTTP 413".to_owned(), None, now, jitter());
                        state.save(path)?;
                        run.stopped.clone_from(&state.last_error);
                        return Ok(());
                    }
                    [only] => {
                        run.skipped += self.skip_too_large(state, only.id)?;
                        state.save(path)?;
                    }
                    more => batch_events = more.len() / 2,
                },
                Sent::Retry { why, retry_after_s } => {
                    state.failed(why, retry_after_s, now, jitter());
                    state.save(path)?;
                    run.stopped.clone_from(&state.last_error);
                    return Ok(());
                }
                Sent::Refused { why } => {
                    state.pause(why, now, jitter());
                    state.save(path)?;
                    run.stopped.clone_from(&state.last_error);
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    /// When the sink is more than `max_backlog` events behind, skip the
    /// oldest down to nine tenths of it, record the skip, and keep the gap to
    /// send. The number of events skipped.
    fn overflow(&self, state: &mut State) -> Result<u64> {
        let Some(head) = self.store.latest_id()? else {
            return Ok(0);
        };
        let cursor = state.cursor.unwrap_or(EventId(0));
        let max = i64::try_from(self.config.max_backlog).unwrap_or(i64::MAX);
        if head.0.saturating_sub(cursor.0) <= max {
            return Ok(0);
        }
        // Room for the events that arrive while the sink catches up, and for
        // the row that records this skip.
        let keep = max - max / 10;
        let skip_to = EventId(head.0 - keep);
        let count = self.store.count_between(cursor, skip_to)?;
        let gap = Gap {
            first: EventId(cursor.0 + 1),
            last: skip_to,
            count,
            reason: GapReason::BacklogFull,
        };
        record_skip(
            self.store,
            &self.sink.id,
            AUDIT_DELIVERY_OVERFLOW,
            &gap.describe(),
        )?;
        state.cursor = Some(skip_to);
        state.skipped = state.skipped.saturating_add(count);
        state.gaps.push(gap);
        Ok(count)
    }

    /// The sink refused event `id` as too large even alone (and trimmed,
    /// `delivery::MAX_EVENT_BYTES`): skip it, record the skip, and keep the
    /// gap to send, as an overflow does. Never a pause: one event must not
    /// stop the sink for good. The number of events skipped.
    fn skip_too_large(&self, state: &mut State, id: EventId) -> Result<u64> {
        let gap = Gap {
            first: id,
            last: id,
            count: 1,
            reason: GapReason::TooLarge,
        };
        record_skip(
            self.store,
            &self.sink.id,
            AUDIT_DELIVERY_TOO_LARGE,
            &gap.describe(),
        )?;
        state.cursor = Some(id);
        state.skipped = state.skipped.saturating_add(1);
        state.gaps.push(gap);
        Ok(1)
    }

    /// An OTLP collector accepted the request with `records` but rejected
    /// `rejected` of its log records, which it says must not be sent again:
    /// the cursor has moved past them, so record the loss and keep it as a
    /// gap to send, as a skip is. `message`, the collector's text, is masked
    /// with the policy's and the sink's own secrets (a collector may echo a
    /// header), then cut, so no cut leaves part of a secret. A request of
    /// delivery's own rows alone is counted but not recorded again, so a
    /// collector that rejects every record cannot make the log grow by
    /// itself. The number of events lost.
    fn rejected(
        &self,
        state: &mut State,
        records: &[Delivered],
        rejected: u64,
        message: &str,
        now_ms: i64,
    ) -> Result<u64> {
        let flat: String = message
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let masked: String = self
            .known
            .redact(&flat)
            .trim()
            .chars()
            .take(MAX_MESSAGE_CHARS)
            .collect();
        let why = if masked.is_empty() {
            format!("the collector rejected {rejected} log record(s)")
        } else {
            format!("the collector rejected {rejected} log record(s): {masked}")
        };
        state.last_error = Some(why.clone());
        state.last_error_ms = Some(now_ms);
        let (Some(first), Some(newest)) = (records.first(), records.last()) else {
            // Only gaps went: no event is lost, the gaps' records are.
            return Ok(0);
        };
        let lost = rejected.min(u64::try_from(records.len()).unwrap_or(u64::MAX));
        let gap = Gap {
            first: first.id,
            last: newest.id,
            count: lost,
            reason: GapReason::Rejected,
        };
        if records.iter().any(|r| r.host != DELIVERY_HOST) {
            let reason = format!("{} ({why})", gap.describe());
            record_skip(self.store, &self.sink.id, AUDIT_DELIVERY_PARTIAL, &reason)?;
        }
        state.skipped = state.skipped.saturating_add(lost);
        state.gaps.push(gap);
        Ok(lost)
    }
}

/// A skip as an audit event: host [`DELIVERY_HOST`], the sink as its
/// session, `rule` ([`AUDIT_DELIVERY_OVERFLOW`], [`AUDIT_DELIVERY_TOO_LARGE`] or
/// [`AUDIT_DELIVERY_PARTIAL`]) and `reason`. Verdict `defer`: it decides no call.
fn record_skip(store: &Store, sink: &str, rule: &str, reason: &str) -> Result<()> {
    let decision = Decision::single(Verdict::Defer, rule, reason.to_owned());
    store
        .record(&NewEvent {
            host: DELIVERY_HOST,
            session_id: sink,
            call_id: None,
            cwd: None,
            tool: "deliver",
            action: None,
            decision: &decision,
            latency_us: 0,
        })
        .context("recording the skipped events in the audit log")?;
    Ok(())
}

/// A number from 0 to 1 from the OS's random source, 0 when it cannot be read.
pub(super) fn jitter() -> f64 {
    let mut byte = [0u8; 1];
    match getrandom::fill(&mut byte) {
        Ok(()) => f64::from(byte[0]) / 255.0,
        Err(_) => 0.0,
    }
}

#[cfg(test)]
mod tests;
