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
    /// How the start is refused, when it is (`HTTP 410` for a used pairing code).
    pub start_refusal: Option<Failure>,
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
            start_refusal: None,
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

/// The key a `cloud_held` fake Cloud sends.
pub(crate) fn cloud_key() -> String {
    "c1".repeat(32)
}

/// A `cloud_held` enrolment answer for `org`, as a Personal or Teams Cloud
/// sends it (ADR-156).
pub(crate) fn enrolled(org: &str) -> serde_json::Value {
    enrolled_as(
        org,
        &json!({ "key_mode": "cloud_held", "org_key": cloud_key() }),
    )
}

/// An enrolment answer for `org` with the key fields `key`, and the names.
pub(crate) fn enrolled_as(org: &str, key: &serde_json::Value) -> serde_json::Value {
    let mut body = json!({
        "org": org, "machine": "m_01hx", "token": "t".repeat(40),
        "api": "https://api.openmoat.example",
        "account_email": "maya@acme.example", "org_name": "Acme Labs"
    });
    for (k, v) in key.as_object().into_iter().flatten() {
        body[k] = v.clone();
    }
    json!({ "enrolled": body })
}

/// The `Enrolled` of an answer [`enrolled_as`] made.
fn answer(key: &serde_json::Value) -> openmoat_protocol::enrol::Enrolled {
    let result: EnrolPollResult =
        serde_json::from_value(json!({ "v": "1.1", "status": enrolled_as("acme-labs", key) }))
            .unwrap();
    match result.status {
        openmoat_protocol::enrol::EnrolStatus::Enrolled(enrolled) => enrolled,
        other => panic!("{other:?}"),
    }
}

/// ADR-156: the override, then the administrator's file, then Cloud's key
/// for `cloud_held`; `customer_held` without a file is refused with the fix.
#[test]
fn the_organisation_key_comes_from_the_override_the_system_file_or_cloud() {
    use org_key::{MISSING, Source, resolve};
    let dir = tempfile::tempdir().unwrap();
    let system = dir.path().join("org.key");
    let cloud_held = answer(&json!({ "key_mode": "cloud_held", "org_key": cloud_key() }));
    let customer = answer(&json!({ "key_mode": "customer_held" }));
    let older = answer(&json!({}));

    let found = resolve(&cloud_held, None, Some(&system)).unwrap();
    assert_eq!(
        (found.hex.as_str(), &found.source),
        (cloud_key().as_str(), &Source::Cloud)
    );
    for refused in [&customer, &older] {
        let error = resolve(refused, None, Some(&system))
            .unwrap_err()
            .to_string();
        assert!(error.ends_with(MISSING), "{error}");
        assert!(error.contains(&system.display().to_string()), "{error}");
    }
    let no_key = answer(&json!({ "key_mode": "cloud_held" }));
    assert!(resolve(&no_key, None, None).is_err());

    let over = zeroize::Zeroizing::new("ab".repeat(32));
    let found = resolve(&customer, Some(&over), Some(&system)).unwrap();
    assert_eq!(found.source, Source::Override);
    assert_eq!(
        resolve(&cloud_held, Some(&over), None)
            .unwrap()
            .hex
            .as_str(),
        over.as_str()
    );

    std::fs::write(&system, format!("{}\n", "AB".repeat(32))).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let perms = |mode| std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(dir.path(), perms(0o700)).unwrap();
        std::fs::set_permissions(&system, perms(0o644)).unwrap();
        assert!(
            resolve(&customer, None, Some(&system)).is_err(),
            "readable by others"
        );
        std::fs::set_permissions(&system, perms(0o600)).unwrap();
    }
    for enrolled in [&customer, &cloud_held] {
        let found = resolve(enrolled, None, Some(&system)).unwrap();
        assert_eq!(found.hex.as_str(), "ab".repeat(32), "lower-cased");
        assert_eq!(found.source, Source::System(system.clone()));
    }
    std::fs::write(&system, "not a key\n").unwrap();
    assert!(resolve(&customer, None, Some(&system)).is_err());
}

impl CloudEndpoint for FakeCloud {
    fn start(&self, message: &EnrolStart) -> Result<EnrolStarted, Failure> {
        self.started.borrow_mut().push(message.clone());
        match &self.start_refusal {
            Some(refusal) => Err(refusal.clone()),
            None => Ok(started(5, 900)),
        }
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

    fn check(&self, _: &MachineToken) -> Result<(), Failure> {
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

/// The wait is told the time the codes have left before each poll.
#[test]
fn the_wait_is_told_the_time_left() {
    let cloud = FakeCloud::answering(vec![Ok(json!("pending")), Ok(enrolled("acme-labs"))]);
    let mut told = Vec::new();
    poll_showing(
        &cloud,
        &FakeClock::default(),
        &started(5, 600),
        &mut |left| {
            told.push(left);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(told, [secs(600), secs(595)]);
}

/// Only an answer's status reads as one; other refusals have none.
#[test]
fn a_refusal_names_its_status() {
    assert_eq!(
        Failure::Refused("HTTP 410".to_owned()).refused_status(),
        Some(410)
    );
    for none in [
        Failure::Refused("Cloud's answer: missing field".to_owned()),
        Failure::Retry("HTTP 503".to_owned()),
        Failure::TokenRefused,
    ] {
        assert_eq!(none.refused_status(), None, "{none:?}");
    }
}

#[test]
fn an_interval_of_zero_still_waits_a_second() {
    let cloud = FakeCloud::answering(vec![Ok(json!("pending")), Ok(enrolled("acme-labs"))]);
    let clock = FakeClock::default();
    poll(&cloud, &clock, &started(0, 900)).unwrap();
    assert_eq!(*clock.waits.borrow(), [secs(1), secs(1)]);
}

#[test]
fn the_api_is_the_flag_else_the_environment_else_the_default() {
    let local = "http://localhost:8080";
    assert_eq!(api_url(Some(local), Some("https://env.example")), local);
    assert_eq!(
        api_url(None, Some("https://env.example")),
        "https://env.example"
    );
    assert_eq!(
        api_url(None, Some("  ")),
        DEFAULT_API,
        "an empty variable is unset"
    );
    assert_eq!(api_url(None, None), DEFAULT_API);
}

#[test]
fn a_local_cloud_page_is_plain_http_to_this_machine_only() {
    let page = |url: &str| -> Result<EnrolStarted, serde_json::Error> {
        serde_json::from_value(json!({
            "v": "1.1", "device_code": "d".repeat(20), "user_code": "KQ7M-4TXD",
            "verification_uri": url, "expires_in": 900, "interval": 5
        }))
    };
    let local = page("http://localhost:5193/cli/authorize?user_code=KQ7M-4TXD").unwrap();
    assert!(local.verification_uri.is_loopback_http());
    assert!(!started(5, 900).verification_uri.is_loopback_http());
    for refused in [
        "http://app.openmoat.example/cli/authorize",
        "http://localhost.example/cli/authorize",
        "http://localhost@evil.example/",
    ] {
        assert!(page(refused).is_err(), "{refused}");
    }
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
