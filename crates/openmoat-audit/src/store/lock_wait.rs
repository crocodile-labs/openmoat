//! Waiting for the database's locks: how long, and how often to look again.
//!
//! Several `openmoat guard` processes write to one audit database, so a
//! writer often finds the lock held for a moment. `SQLite`'s own busy timeout
//! looks again after 1, 2, 5 ... ms and then only every 100 ms, so a writer
//! that has waited a while looks far less often than one that just arrived:
//! under steady contention the newcomers keep taking the lock and the oldest
//! waiter can run out of time while the lock was free many times. A guard that
//! runs out of time cannot record its call and denies it (`kernel-error`), so
//! a busy machine blocked agents although nothing was wrong with the log.
//!
//! [`install`] replaces that handler with one that looks again every 4 to 8
//! milliseconds, a little apart from the other waiters, for the same
//! [`BUSY_TIMEOUT_MS`] of wall-clock time from the first refusal: every waiter
//! gets the same chances, and the wait still ends.
//!
//! The one write `SQLite` gives no busy handler at all is turning a new
//! database's journal into WAL mode: it upgrades a read lock to a write lock,
//! which `SQLite` refuses at once instead of risking a deadlock.
//! [`retry_busy`] waits for that step the same way.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rusqlite::{Connection, ErrorCode};

use super::BUSY_TIMEOUT_MS;

/// The longest pause between two looks at a held lock.
const MAX_PAUSE: Duration = Duration::from_millis(8);

/// One wait for a lock: started at the first refusal, over after
/// [`BUSY_TIMEOUT_MS`] of wall-clock time.
#[derive(Debug, Clone, Copy)]
pub(super) struct Wait {
    started: Instant,
    budget: Duration,
}

impl Wait {
    /// A wait that starts now and lasts the store's busy timeout.
    pub(super) fn starting(now: Instant) -> Self {
        Self::with_budget(now, Duration::from_millis(BUSY_TIMEOUT_MS))
    }

    /// A wait that starts at `now` and lasts `budget`.
    pub(super) fn with_budget(now: Instant, budget: Duration) -> Self {
        Self {
            started: now,
            budget,
        }
    }

    /// How long to pause before look number `count + 1` at `now`, or `None`
    /// when the wait is over. The pause starts at 1 ms, settles at 4 ms after
    /// the first looks, and never passes the end of the wait; `spread` (any
    /// number that differs between waiters) lengthens it by up to as much
    /// again, at most [`MAX_PAUSE`], so waiters that were refused together do
    /// not all look again at the same moment.
    pub(super) fn pause(&self, count: u32, now: Instant, spread: u64) -> Option<Duration> {
        let left = self
            .budget
            .checked_sub(now.saturating_duration_since(self.started))
            .filter(|left| !left.is_zero())?;
        let base_us = 1_000u64 << count.min(2);
        let extra_us = spread % (base_us + 1);
        Some(
            Duration::from_micros(base_us + extra_us)
                .min(MAX_PAUSE)
                .min(left),
        )
    }
}

/// A number that differs between waiters and between looks, to spread the
/// pauses ([`Wait::pause`]); no randomness is needed, only difference.
fn spread(count: u32) -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::from(d.subsec_nanos()));
    let mixed = u64::from(std::process::id())
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(u64::from(count).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        ^ nanos;
    mixed.rotate_left(17)
}

/// Install the busy handler on `conn`. While `waits` is `false` a held lock
/// is refused at once (`Store::try_set_session_cache`).
pub(super) fn install(conn: &mut Connection, waits: &Arc<AtomicBool>) -> rusqlite::Result<()> {
    let waits = Arc::clone(waits);
    let mut wait: Option<Wait> = None;
    conn.busy_handler(Some(move |count: i32| {
        if !waits.load(Ordering::Relaxed) {
            return false;
        }
        let now = Instant::now();
        let count = u32::try_from(count).unwrap_or(0);
        // `count` is 0 at the first refusal of each lock request: a new wait.
        if count == 0 || wait.is_none() {
            wait = Some(Wait::starting(now));
        }
        let Some(current) = wait else {
            return false;
        };
        match current.pause(count, now, spread(count)) {
            Some(pause) => {
                std::thread::sleep(pause);
                true
            }
            None => false,
        }
    }))
}

/// Run `step` until it does not fail with a held lock, pausing as the busy
/// handler does, for at most the busy timeout; then its last result.
pub(super) fn retry_busy<T>(mut step: impl FnMut() -> rusqlite::Result<T>) -> rusqlite::Result<T> {
    let wait = Wait::starting(Instant::now());
    let mut count = 0u32;
    loop {
        let result = step();
        let busy = matches!(
            &result,
            Err(rusqlite::Error::SqliteFailure(error, _))
                if matches!(error.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
        );
        if !busy {
            return result;
        }
        match wait.pause(count, Instant::now(), spread(count)) {
            Some(pause) => std::thread::sleep(pause),
            None => return result,
        }
        count = count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pause_settles_at_a_few_milliseconds_and_stays_there() {
        let start = Instant::now();
        let wait = Wait::with_budget(start, Duration::from_secs(2));
        for count in 0..10_000 {
            for spread in [0, 1, 499, 1_000_003, u64::MAX] {
                let pause = wait.pause(count, start, spread).expect("time is left");
                assert!(pause >= Duration::from_millis(1), "{count}: {pause:?}");
                assert!(pause <= MAX_PAUSE, "{count}: {pause:?}");
            }
        }
        // A waiter that has waited long looks again as often as a new one:
        // the pause no longer grows after the first few looks.
        assert_eq!(wait.pause(3, start, 0), wait.pause(9_999, start, 0));
    }

    #[test]
    fn the_wait_ends_at_its_budget_and_never_pauses_past_it() {
        let start = Instant::now();
        let wait = Wait::with_budget(start, Duration::from_millis(2_000));
        assert_eq!(
            wait.pause(5, start + Duration::from_millis(1_999), 0),
            Some(Duration::from_millis(1))
        );
        assert_eq!(wait.pause(5, start + Duration::from_millis(2_000), 0), None);
        assert_eq!(wait.pause(0, start + Duration::from_secs(60), 0), None);
    }

    #[test]
    fn the_busy_timeout_is_the_budget() {
        let start = Instant::now();
        let wait = Wait::starting(start);
        let end = start + Duration::from_millis(BUSY_TIMEOUT_MS);
        let just_before = start + Duration::from_millis(BUSY_TIMEOUT_MS - 1);
        assert!(wait.pause(1, just_before, 0).is_some());
        assert_eq!(wait.pause(1, end, 0), None);
    }

    #[test]
    fn spreads_differ_between_looks() {
        let all: std::collections::HashSet<u64> = (0..64).map(spread).collect();
        assert!(all.len() > 1);
    }
}
