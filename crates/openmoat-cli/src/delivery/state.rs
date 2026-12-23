//! Each sink's progress (`~/.moat/delivery/<sink>.json`): the last event it
//! accepted, the failures since, when to try again, and the gaps it has yet
//! to be told about. The audit log itself is the queue (ADR-081): this file
//! holds a position in it, never a copy of an event.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result};
use openmoat_audit::EventId;
use openmoat_audit::delivery::Gap;
use serde::{Deserialize, Serialize};

use crate::home::{Home, write_private};

/// The first wait after a failure; it doubles with each failure after.
const FIRST_WAIT: Duration = Duration::from_secs(5);
/// The longest wait between two tries.
pub const MAX_WAIT: Duration = Duration::from_mins(15);
/// The longest `Retry-After` honoured.
const MAX_RETRY_AFTER: Duration = Duration::from_hours(1);
/// How long a sink waits after a refusal (a `401`, a `404`) before a run no
/// person asked for tries it once more (ADR-168).
pub const PAUSE_WAIT: Duration = Duration::from_hours(1);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    /// The newest event the sink accepted, or the one before where it
    /// started; `None` before its first run. `0` is before the first event,
    /// which [`EventId`]'s own reading refuses (no event has that id), so
    /// the file writes and reads it through [`hex_id`].
    #[serde(default, with = "hex_id")]
    pub cursor: Option<EventId>,
    /// Failed tries since the last accepted request.
    #[serde(default)]
    pub failures: u32,
    /// Not before this time (ms) unless a person runs `flush`: after a
    /// failure, the backoff; after a refusal, [`PAUSE_WAIT`].
    #[serde(default)]
    pub next_attempt_ms: i64,
    /// Why the sink stopped: an answer that trying again soon cannot change
    /// (a `401`, a `404`). A run no person asked for tries once more at
    /// `next_attempt_ms`, an hour on; a person's `openmoat audit deliver
    /// flush` tries at once. Cleared when the sink accepts a request.
    #[serde(default)]
    pub paused: Option<String>,
    /// The last failure, kept after a success for `status`.
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_error_ms: Option<i64>,
    #[serde(default)]
    pub last_success_ms: Option<i64>,
    /// Events the sink accepted, all told.
    #[serde(default)]
    pub delivered: u64,
    /// Events skipped because the sink fell too far behind, all told.
    #[serde(default)]
    pub skipped: u64,
    /// Gaps recorded and not yet accepted by the sink: sent with the next
    /// request, whatever it carries.
    #[serde(default)]
    pub gaps: Vec<Gap>,
    /// A Cloud sink's inventory, kept apart from the decisions: its failures
    /// never move the fields above, except a `401`, which pauses the sink
    /// as it does for decisions. Left out of the file while unused.
    #[serde(default, skip_serializing_if = "InventoryState::unused")]
    pub inventory: InventoryState,
    /// When a Cloud sink last asked its Cloud which message version it reads
    /// (ms, ADR-173): a run no person asked for asks at most once a day.
    /// Left out of the file while unused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol_asked_ms: Option<i64>,
}

/// How often a Cloud sink collects the inventory at most.
pub const COLLECT_EVERY: Duration = Duration::from_mins(10);
/// How long an unchanged inventory goes unsent at most.
pub const RESEND_EVERY: Duration = Duration::from_hours(24);
/// How long a Cloud sink waits after Cloud refused its inventory (any `4xx`
/// but `401`, `408`, `413` and `429`) before it tries again.
pub const INVENTORY_REFUSED_WAIT: Duration = Duration::from_hours(24);

/// A Cloud sink's inventory (ADR-172): when it was last collected and sent,
/// what was sent, and its own failures and wait.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryState {
    /// When the inventory was last collected (ms).
    #[serde(default)]
    pub checked_ms: Option<i64>,
    /// When Cloud last accepted it (ms).
    #[serde(default)]
    pub sent_ms: Option<i64>,
    /// SHA-256 of the snapshot Cloud last accepted, as written but with its
    /// `generated_ms` at 0: what tells a changed inventory from the same.
    #[serde(default)]
    pub sent_digest: Option<String>,
    /// The digest of a snapshot Cloud refused as too large even without its
    /// config files: not sent again until the inventory changes.
    #[serde(default)]
    pub too_large_digest: Option<String>,
    /// Failed tries since the last accepted one.
    #[serde(default)]
    pub failures: u32,
    /// Not before this time (ms) unless a person asks.
    #[serde(default)]
    pub next_attempt_ms: i64,
    /// The last failure; cleared when Cloud accepts the inventory.
    #[serde(default)]
    pub last_error: Option<String>,
}

impl InventoryState {
    fn unused(&self) -> bool {
        *self == Self::default()
    }

    /// The earliest time (ms) a run no person asked for collects again.
    pub fn due_ms(&self) -> i64 {
        let spaced = self.checked_ms.map_or(0, |checked| {
            checked.saturating_add(i64::try_from(COLLECT_EVERY.as_millis()).unwrap_or(i64::MAX))
        });
        self.next_attempt_ms.max(spaced)
    }
}

impl State {
    pub fn path(home: &Home, sink: &str) -> PathBuf {
        home.delivery_dir().join(format!("{sink}.json"))
    }

    /// The sink's state; a missing file is a sink that never ran.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("reading {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        write_private(path, &serde_json::to_vec_pretty(self)?)
    }

    /// Whether a run that no person asked for may try now: once the wait
    /// after a failure, or after a refusal, is over.
    pub fn due(&self, now_ms: i64) -> bool {
        now_ms >= self.next_attempt_ms
    }

    /// The sink accepted every event up to `last` and the gaps sent with them.
    pub fn accepted(&mut self, last: Option<EventId>, events: u64, now_ms: i64) {
        if let Some(last) = last {
            self.cursor = Some(last);
        }
        self.delivered = self.delivered.saturating_add(events);
        self.gaps.clear();
        self.failures = 0;
        self.next_attempt_ms = 0;
        self.paused = None;
        self.last_success_ms = Some(now_ms);
    }

    /// A failure that may pass: wait, longer each time, or as the sink asked.
    /// `jitter` (0 to 1) spreads machines that failed together.
    pub fn failed(&mut self, why: String, retry_after_s: Option<u64>, now_ms: i64, jitter: f64) {
        self.failures = self.failures.saturating_add(1);
        let wait = backoff(self.failures, retry_after_s, jitter);
        self.next_attempt_ms = now_ms.saturating_add(i64::try_from(wait.as_millis()).unwrap_or(0));
        self.last_error = Some(why);
        self.last_error_ms = Some(now_ms);
    }

    /// An answer that trying again soon cannot change: no run no person asked
    /// for tries before [`PAUSE_WAIT`] is over, plus up to a fifth more by
    /// `jitter` (0 to 1), so machines refused together do not come back
    /// together. A refusal after that try pauses it again.
    pub fn pause(&mut self, why: String, now_ms: i64, jitter: f64) {
        self.failures = self.failures.saturating_add(1);
        let wait = PAUSE_WAIT + PAUSE_WAIT.mul_f64(jitter.clamp(0.0, 1.0) / 5.0);
        self.next_attempt_ms = now_ms.saturating_add(i64::try_from(wait.as_millis()).unwrap_or(0));
        self.paused = Some(why.clone());
        self.last_error = Some(why);
        self.last_error_ms = Some(now_ms);
    }
}

/// A sink's cursor in its state file: lowercase hex as every event id, and
/// `0`, the place before the first event where a sink that starts with the
/// whole log, or with an empty one, stands until it accepts an event.
mod hex_id {
    use openmoat_audit::EventId;
    use serde::{Deserialize as _, Deserializer, Serializer, de::Error as _};

    #[expect(
        clippy::ref_option,
        reason = "serde's `with` passes the field by reference"
    )]
    pub fn serialize<S: Serializer>(cursor: &Option<EventId>, out: S) -> Result<S::Ok, S::Error> {
        match cursor {
            Some(id) => out.serialize_some(&id.to_string()),
            None => out.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<Option<EventId>, D::Error> {
        let Some(text) = Option::<String>::deserialize(input)? else {
            return Ok(None);
        };
        i64::from_str_radix(&text, 16)
            .ok()
            .filter(|id| *id >= 0)
            .map(|id| Some(EventId(id)))
            .ok_or_else(|| D::Error::custom(format!("invalid cursor `{text}`; expected hex")))
    }
}

/// `FIRST_WAIT` doubled per failure after the first, at most `MAX_WAIT`, plus
/// up to a fifth more by `jitter`; a longer `Retry-After` wins, up to an hour.
pub fn backoff(failures: u32, retry_after_s: Option<u64>, jitter: f64) -> Duration {
    let doubled = FIRST_WAIT.saturating_mul(1u32 << failures.saturating_sub(1).min(16));
    let base = doubled.min(MAX_WAIT);
    let spread = base.mul_f64(jitter.clamp(0.0, 1.0) / 5.0);
    let asked = retry_after_s
        .map(Duration::from_secs)
        .unwrap_or_default()
        .min(MAX_RETRY_AFTER);
    (base + spread).max(asked)
}

#[cfg(test)]
mod tests;
