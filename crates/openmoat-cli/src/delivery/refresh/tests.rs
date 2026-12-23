use std::cell::Cell;

use openmoat_protocol::{CURRENT, V1_1, V1_2, Version};
use serde_json::json;

use super::*;

const HOUR: i64 = 3_600_000;

/// One step at `now`, Cloud answering `answer`: the outcome and whether it
/// was asked.
fn tick(
    state: &mut State,
    recorded: Version,
    now: i64,
    forced: bool,
    answer: Result<Option<Version>, String>,
) -> (Outcome, bool) {
    let asked = Cell::new(false);
    let outcome = step(state, recorded, now, forced, || {
        asked.set(true);
        answer
    });
    (outcome, asked.get())
}

/// The version before this build's, of the same major.
fn older() -> Version {
    Version::new(CURRENT.major, CURRENT.minor - 1)
}

#[test]
fn a_machine_enrolled_at_an_older_version_picks_up_the_newer_one_cloud_reads() {
    let mut state = State::default();
    let (outcome, asked) = tick(&mut state, older(), 0, false, Ok(Some(CURRENT)));
    assert!(asked);
    assert_eq!(
        outcome,
        Outcome::Raised {
            from: older(),
            to: CURRENT
        }
    );
    assert_eq!(state.protocol_asked_ms, Some(0));
    // A Cloud upgraded part of the way: raised that far.
    assert_eq!(raised(V1_1, Some(V1_2)), Some(V1_2));
    // At this build's version already: nothing is asked.
    let mut state = State::default();
    assert_eq!(
        tick(&mut state, CURRENT, 0, true, Ok(Some(CURRENT))),
        (Outcome::Current, false)
    );
    assert_eq!(state, State::default());
}

#[test]
fn the_version_never_goes_above_what_this_build_writes() {
    let newer = Version::new(CURRENT.major, CURRENT.minor + 1);
    assert_eq!(raised(older(), Some(newer)), Some(CURRENT));
    let mut state = State::default();
    assert_eq!(
        tick(&mut state, older(), 0, false, Ok(Some(newer))).0,
        Outcome::Raised {
            from: older(),
            to: CURRENT
        }
    );
    // Another major is another protocol: nothing changes.
    let next_major = Version::new(CURRENT.major + 1, 0);
    assert_eq!(raised(older(), Some(next_major)), None);
}

#[test]
fn the_version_never_goes_down() {
    for answer in [older(), V1_1, Version::new(1, 0)] {
        assert_eq!(raised(older(), Some(answer)), None, "{answer}");
        let mut state = State::default();
        assert_eq!(
            tick(&mut state, older(), 0, false, Ok(Some(answer))).0,
            Outcome::Unchanged
        );
    }
    // A document that names no version changes nothing either.
    assert_eq!(raised(older(), None), None);
    let mut state = State::default();
    assert_eq!(
        tick(&mut state, older(), 0, false, Ok(None)).0,
        Outcome::Unchanged
    );
}

#[test]
fn a_cloud_that_does_not_answer_changes_nothing_and_delivery_goes_on() {
    let mut state = State {
        failures: 2,
        next_attempt_ms: 7,
        ..State::default()
    };
    let before = state.clone();
    let (outcome, _) = tick(&mut state, older(), 0, false, Err("down".to_owned()));
    assert_eq!(outcome, Outcome::Failed("down".to_owned()));
    // Only the time it asked moved: the decisions' fields are as they were.
    assert_eq!(
        State {
            protocol_asked_ms: None,
            ..state.clone()
        },
        before
    );

    // Through the real client, against a port nothing listens on: the
    // record on disk is byte for byte what it was.
    let dir = tempfile::tempdir().unwrap();
    let record = json!({
        "org": "acme-labs", "machine": "m_01hx", "api": "http://127.0.0.1:9", "name": null,
        "protocol": older().to_string(), "key_mode": "cloud_held", "enrolled_ms": 1
    })
    .to_string();
    std::fs::write(dir.path().join("cloud.enrolment.json"), &record).unwrap();
    let api = Endpoint::parse("http://127.0.0.1:9").unwrap();
    let mut state = State::default();
    let outcome = refresh(&mut state, dir.path(), &api, 0, true);
    assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
    let kept = std::fs::read_to_string(dir.path().join("cloud.enrolment.json")).unwrap();
    assert_eq!(kept, record);
    // No enrolment at all: a failure, never a panic or an error.
    let empty = tempfile::tempdir().unwrap();
    assert!(matches!(
        refresh(&mut State::default(), empty.path(), &api, 0, true),
        Outcome::Failed(_)
    ));
}

#[test]
fn it_asks_at_most_once_a_day() {
    let mut state = State::default();
    let unchanged = || -> Result<Option<Version>, String> { Ok(Some(older())) };
    assert!(tick(&mut state, older(), 0, false, unchanged()).1);
    assert_eq!(
        tick(&mut state, older(), 23 * HOUR, false, unchanged()),
        (Outcome::NotDue, false)
    );
    // A person's request asks at once.
    assert!(tick(&mut state, older(), 23 * HOUR, true, unchanged()).1);
    assert_eq!(state.protocol_asked_ms, Some(23 * HOUR));
    assert!(!tick(&mut state, older(), 46 * HOUR, false, unchanged()).1);
    assert!(tick(&mut state, older(), 47 * HOUR, false, unchanged()).1);
    // A failure counts as asking.
    assert!(tick(&mut state, older(), 72 * HOUR, false, Err("down".into())).1);
    assert!(!tick(&mut state, older(), 73 * HOUR, false, unchanged()).1);

    // The time is kept in the sink's state file and read back.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cloud.json");
    state.save(&path).unwrap();
    assert_eq!(State::load(&path).unwrap(), state);
    State::default().save(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("protocol_asked_ms"), "{text}");
}
