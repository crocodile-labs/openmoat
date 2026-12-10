//! Polling until the person finishes the sign-in (RFC 8628 3.4 and 3.5):
//! every `interval` seconds, at least one; `slow_down` sets a longer wait
//! for this and every later poll; `denied` and `expired` stop; a request
//! that fails in a way that may pass waits twice as long each time, up to a
//! minute. Nothing polls past the codes' expiry, capped at 30 minutes, so
//! a Cloud that answers `pending` for ever cannot hold the command.

use std::time::Duration;

use anyhow::{Result, bail};
use openmoat_protocol::Version;
use openmoat_protocol::enrol::{EnrolPoll, EnrolStarted, EnrolStatus, Enrolled};

use super::endpoint::{CloudEndpoint, Failure};

/// The least wait between two polls.
const MIN_INTERVAL: Duration = Duration::from_secs(1);
/// The longest wait after failed requests.
const MAX_BACKOFF: Duration = Duration::from_mins(1);
/// The longest a sign-in is waited for, whatever Cloud says.
const MAX_WAIT: Duration = Duration::from_mins(30);

/// Time, for the poll loop: the real one, or a test's.
pub trait Clock {
    /// Time since some fixed point.
    fn elapsed(&self) -> Duration;
    /// Wait `wait`.
    fn sleep(&self, wait: Duration);
}

/// The system's clock.
#[derive(Debug)]
pub struct SystemClock(std::time::Instant);

impl SystemClock {
    #[must_use]
    pub fn start() -> Self {
        Self(std::time::Instant::now())
    }
}

impl Clock for SystemClock {
    fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }

    fn sleep(&self, wait: Duration) {
        std::thread::sleep(wait);
    }
}

/// How a sign-in ended.
#[derive(Debug)]
pub enum Outcome {
    /// Done: the machine's id, its token, and the version Cloud wrote.
    Enrolled(Box<Enrolled>, Version),
    /// The person refused.
    Denied,
    /// The codes expired before the person finished.
    Expired,
}

/// Poll `endpoint` for the sign-in `started` began until it ends.
pub fn poll(
    endpoint: &dyn CloudEndpoint,
    clock: &dyn Clock,
    started: &EnrolStarted,
) -> Result<Outcome> {
    poll_showing(endpoint, clock, started, &mut |_| Ok(()))
}

/// [`poll`], telling `waiting` before each wait how long the codes have
/// left, so a terminal can count down.
pub fn poll_showing(
    endpoint: &dyn CloudEndpoint,
    clock: &dyn Clock,
    started: &EnrolStarted,
    waiting: &mut dyn FnMut(Duration) -> Result<()>,
) -> Result<Outcome> {
    let deadline = clock.elapsed() + Duration::from_secs(started.expires_in.into()).min(MAX_WAIT);
    let mut interval = Duration::from_secs(started.interval.into()).max(MIN_INTERVAL);
    let mut wait = interval;
    let request = EnrolPoll {
        v: openmoat_protocol::CURRENT,
        device_code: started.device_code.clone(),
    };
    loop {
        if clock.elapsed() + wait > deadline {
            return Ok(Outcome::Expired);
        }
        waiting(deadline.saturating_sub(clock.elapsed()))?;
        clock.sleep(wait);
        match endpoint.poll(&request) {
            Ok(result) => match result.status {
                EnrolStatus::Pending => wait = interval,
                EnrolStatus::SlowDown { interval: asked } => {
                    interval = interval.max(Duration::from_secs(asked.into()));
                    wait = interval;
                }
                EnrolStatus::Denied => return Ok(Outcome::Denied),
                EnrolStatus::Expired => return Ok(Outcome::Expired),
                EnrolStatus::Enrolled(enrolled) => {
                    return Ok(Outcome::Enrolled(Box::new(enrolled), result.v));
                }
            },
            Err(Failure::Retry(_)) => wait = (wait * 2).min(MAX_BACKOFF).max(interval),
            Err(why @ (Failure::Refused(_) | Failure::TokenRefused)) => {
                bail!("OpenMoat Cloud refused the sign-in: {why}")
            }
        }
    }
}
