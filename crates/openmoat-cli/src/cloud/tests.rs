//! The device flow against an in-process fake Cloud and a fake clock, and the
//! sink's edits of `delivery.yaml`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Duration;

use openmoat_protocol::enrol::{
    EnrolPoll, EnrolPollResult, EnrolStart, EnrolStarted, MachineToken,
};
use openmoat_protocol::ids::OrgSlug;
use openmoat_protocol::report::MachineLeave;
use serde_json::json;

use super::endpoint::Failure;
use super::*;
use crate::home::Home;

/// A Cloud that answers each poll from a script, and records what it got.
pub(crate) struct FakeCloud {
    pub polls: RefCell<VecDeque<Result<EnrolPollResult, Failure>>>,
    pub started: RefCell<Vec<EnrolStart>>,
    pub left: RefCell<Vec<MachineLeave>>,
    pub leave_answer: Result<(), Failure>,
}

impl FakeCloud {
    pub(crate) fn answering(statuses: Vec<Result<serde_json::Value, Failure>>) -> Self {
        let polls = statuses
            .into_iter()
            .map(|s| {
                s.map(|status| {
                    serde_json::from_value(json!({ "v": "1.1", "status": status })).unwrap()
                })
            })
            .collect();
        Self {
            polls: RefCell::new(polls),
            started: RefCell::default(),
            left: RefCell::default(),
            leave_answer: Ok(()),
        }
    }
}

/// A request that failed in a way that may pass.
pub(crate) fn failure(why: &str) -> Failure {
    Failure::Retry(why.to_owned())
}

pub(crate) fn started(interval: u32, expires_in: u32) -> EnrolStarted {
    serde_json::from_value(json!({
        "v": "1.1", "device_code": "d".repeat(20), "user_code": "KQ7M-4TXD",
        "verification_uri": "https://app.openmoat.example/device",
        "expires_in": expires_in, "interval": interval
    }))
    .unwrap()
}

pub(crate) fn enrolled(org: &str) -> serde_json::Value {
    json!({ "enrolled": {
        "org": org, "machine": "m_01hx", "token": "t".repeat(40),
        "api": "https://api.openmoat.example"
    } })
}

impl CloudEndpoint for FakeCloud {
    fn start(&self, message: &EnrolStart) -> Result<EnrolStarted, Failure> {
        self.started.borrow_mut().push(message.clone());
        Ok(started(5, 900))
    }

    fn poll(&self, _: &EnrolPoll) -> Result<EnrolPollResult, Failure> {
        self.polls
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| Err(Failure::Refused("the script ran out".to_owned())))
    }

    fn leave(&self, _: &MachineToken, message: &MachineLeave) -> Result<(), Failure> {
        self.left.borrow_mut().push(message.clone());
        self.leave_answer.clone()
    }
}

/// A clock that only moves when slept on, and records each wait.
#[derive(Default)]
pub(crate) struct FakeClock {
    now: RefCell<Duration>,
    pub waits: RefCell<Vec<Duration>>,
}

impl Clock for FakeClock {
    fn elapsed(&self) -> Duration {
        *self.now.borrow()
    }

    fn sleep(&self, wait: Duration) {
        *self.now.borrow_mut() += wait;
        self.waits.borrow_mut().push(wait);
    }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn pending_then_enrolled_polls_at_the_interval() {
    let cloud = FakeCloud::answering(vec![
        Ok(json!("pending")),
        Ok(json!("pending")),
        Ok(enrolled("acme-labs")),
    ]);
    let clock = FakeClock::default();
    let outcome = poll(&cloud, &clock, &started(5, 900)).unwrap();
    assert!(matches!(outcome, Outcome::Enrolled(..)), "{outcome:?}");
    assert_eq!(*clock.waits.borrow(), [secs(5), secs(5), secs(5)]);
}

#[test]
fn slow_down_keeps_the_longer_interval_for_every_later_poll() {
    let cloud = FakeCloud::answering(vec![
        Ok(json!({ "slow_down": { "interval": 10 } })),
        Ok(json!("pending")),
        Ok(json!({ "slow_down": { "interval": 2 } })),
        Ok(json!("pending")),
        Ok(json!("denied")),
    ]);
    let clock = FakeClock::default();
    let outcome = poll(&cloud, &clock, &started(5, 900)).unwrap();
    assert!(matches!(outcome, Outcome::Denied), "{outcome:?}");
    assert_eq!(
        *clock.waits.borrow(),
        [secs(5), secs(10), secs(10), secs(10), secs(10)],
        "a shorter slow_down never shortens the wait"
    );
}

#[test]
fn expiry_stops_the_poll_whether_cloud_says_so_or_not() {
    let cloud = FakeCloud::answering(vec![Ok(json!("expired"))]);
    let outcome = poll(&cloud, &FakeClock::default(), &started(5, 900)).unwrap();
    assert!(matches!(outcome, Outcome::Expired));
    // A Cloud that says `pending` for ever: the codes' own expiry ends it.
    let forever = FakeCloud::answering((0..100).map(|_| Ok(json!("pending"))).collect());
    let clock = FakeClock::default();
    let outcome = poll(&forever, &clock, &started(5, 30)).unwrap();
    assert!(matches!(outcome, Outcome::Expired));
    assert!(clock.elapsed() <= secs(30), "{:?}", clock.elapsed());
    // An expiry of a day is capped at 30 minutes.
    let clock = FakeClock::default();
    let forever = FakeCloud::answering((0..2000).map(|_| Ok(json!("pending"))).collect());
    assert!(matches!(
        poll(&forever, &clock, &started(1, 86_400)).unwrap(),
        Outcome::Expired
    ));
    assert!(clock.elapsed() <= secs(30 * 60));
}

#[test]
fn failures_back_off_and_a_refusal_stops() {
    let cloud = FakeCloud::answering(vec![
        Err(Failure::Retry("HTTP 503".to_owned())),
        Err(Failure::Retry("cannot reach".to_owned())),
        Ok(json!("pending")),
        Ok(enrolled("acme-labs")),
    ]);
    let clock = FakeClock::default();
    poll(&cloud, &clock, &started(2, 900)).unwrap();
    assert_eq!(*clock.waits.borrow(), [secs(2), secs(4), secs(8), secs(2)]);
    let refused = FakeCloud::answering(vec![Err(Failure::Refused("HTTP 400".to_owned()))]);
    let error = poll(&refused, &FakeClock::default(), &started(2, 900)).unwrap_err();
    assert!(error.to_string().contains("HTTP 400"), "{error}");
}

#[test]
fn an_interval_of_zero_still_waits_a_second() {
    let cloud = FakeCloud::answering(vec![Ok(json!("pending")), Ok(enrolled("acme-labs"))]);
    let clock = FakeClock::default();
    poll(&cloud, &clock, &started(0, 900)).unwrap();
    assert_eq!(*clock.waits.borrow(), [secs(1), secs(1)]);
}

#[test]
fn the_api_is_https_and_paths_follow_its_own() {
    let api = api("https://api.openmoat.example/base/").unwrap();
    assert_eq!(at(&api, "/v1/enrol/start").path, "/base/v1/enrol/start");
    assert_eq!(at(&super::api(DEFAULT_API).unwrap(), "/v1/x").path, "/v1/x");
    assert!(super::api("ftp://api.openmoat.example").is_err());
    assert!(
        super::api("http://api.openmoat.example").is_err(),
        "plain http off the machine"
    );
}

fn home() -> (tempfile::TempDir, Home) {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    (dir, home)
}

const OWN: &str = "version: 1\nmachine: build-01\n# my collector\nsinks:\n  - id: collector\n    \
                   otlp: http://127.0.0.1:4318/v1/logs\n";

#[test]
fn the_sink_is_added_and_taken_out_leaving_the_rest_as_written() {
    let (_dir, home) = home();
    let org = OrgSlug::new("acme-labs").unwrap();
    let fresh = add_sink(&home, None, DEFAULT_API, &org, "m_01hx").unwrap();
    assert!(fresh.contains("machine: m_01hx\n"));
    assert!(fresh.contains("share: []\n") && fresh.contains("full_text: false\n"));
    assert_eq!(remove_sink(&home, &fresh).unwrap(), Removed::Emptied);

    let added = add_sink(&home, Some(OWN), DEFAULT_API, &org, "unused").unwrap();
    assert!(
        added.starts_with(OWN),
        "the person's text stays first, as written"
    );
    let config = crate::delivery::config_parse(&added, &home).unwrap();
    let cloud = config.sinks[1].cloud.as_ref().unwrap();
    assert_eq!(cloud.share, openmoat_protocol::Share::none());
    assert_eq!(
        remove_sink(&home, &added).unwrap(),
        Removed::Rewritten(OWN.to_owned())
    );
    assert_eq!(remove_sink(&home, OWN).unwrap(), Removed::Absent);

    let error = add_sink(&home, Some(&added), DEFAULT_API, &org, "x").unwrap_err();
    assert!(error.to_string().contains("enrolled already"), "{error}");
}

#[test]
fn a_file_the_sink_cannot_be_appended_to_is_refused_before_any_sign_in() {
    let (_dir, home) = home();
    let org = OrgSlug::new("acme-labs").unwrap();
    // `sinks:` is not last: an appended entry would land under another key.
    let text = "version: 1\nsinks:\n  - id: collector\n    otlp: http://127.0.0.1:4318/v1/logs\n\
                machine: build-01\n";
    let error = add_sink(&home, Some(text), DEFAULT_API, &org, "x").unwrap_err();
    assert!(
        error.to_string().contains("add this under it yourself"),
        "{error}"
    );
    let named = OWN.replace("id: collector", "id: cloud");
    assert!(add_sink(&home, Some(&named), DEFAULT_API, &org, "x").is_err());
}
