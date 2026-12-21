use std::cell::RefCell;

use openmoat_protocol::CURRENT;
use openmoat_protocol::inventory::InventorySnapshot;
use serde_json::json;

use super::*;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

/// A snapshot whose lock has `drifted` drifted files: a different count is a
/// changed inventory; a different `generated_ms` is the same one.
fn snapshot(drifted: u32, generated_ms: i64) -> InventorySnapshot {
    with_events(drifted, generated_ms, 7)
}

/// The same snapshot with `events` audit events.
fn with_events(drifted: u32, generated_ms: i64, events: u64) -> InventorySnapshot {
    serde_json::from_value(json!({
        "v": CURRENT.to_string(), "machine": "m_01hx", "generated_ms": generated_ms,
        "openmoat_version": "1.0.0", "os": "macos", "arch": "aarch64", "agents": [],
        "policy": {
            "sha256": null, "loads": true, "source": "local", "team": null, "packs": [],
            "deny_rules": 0, "allow_rules": 0, "review_rules": 0
        },
        "lock": { "present": true, "intact": true, "pinned": 1, "drifted": drifted },
        "audit": { "events": events, "checkpoint_size": null, "checkpoint_holds": null },
        "mcp": { "servers": 0, "pinned": 0, "proxied_tools": 0, "held_tools": 0 },
        "foreign_hooks": { "mode": "hold", "recorded": 0, "waiting": 0, "holding": 0 }
    }))
    .unwrap()
}

/// One unforced step at `now` with an inventory of `drifted` drifted files,
/// every request answered `answer`: the outcome and how many requests went.
fn tick(state: &mut State, now: i64, drifted: u32, answer: &Sent) -> (Outcome, usize) {
    let sent = RefCell::new(0);
    let outcome = step(
        state,
        now,
        false,
        0.0,
        || Ok(snapshot(drifted, now)),
        |_| {
            *sent.borrow_mut() += 1;
            Ok(answer.clone())
        },
    );
    (outcome, sent.into_inner())
}

#[test]
fn inventory_is_sent_when_it_changes_or_once_a_day() {
    let mut state = State::default();
    let ok = Sent::Accepted;
    // The first one goes at once.
    assert_eq!(
        tick(&mut state, 0, 1, &ok),
        (Outcome::Sent { slim: false }, 1)
    );
    assert_eq!(state.inventory.sent_ms, Some(0));
    // Not collected again within ten minutes, changed or not.
    assert_eq!(tick(&mut state, 9 * MINUTE, 2, &ok), (Outcome::NotDue, 0));
    // Collected again, the same but for its time: not sent.
    assert_eq!(
        tick(&mut state, 10 * MINUTE, 1, &ok),
        (Outcome::Unchanged, 0)
    );
    assert_eq!(state.inventory.checked_ms, Some(10 * MINUTE));
    // Changed: sent.
    assert_eq!(tick(&mut state, 20 * MINUTE, 2, &ok).1, 1);
    assert_eq!(state.inventory.sent_ms, Some(20 * MINUTE));
    // The same for a day: sent once more, then not.
    assert_eq!(tick(&mut state, 23 * HOUR, 2, &ok), (Outcome::Unchanged, 0));
    assert_eq!(tick(&mut state, 24 * HOUR + 20 * MINUTE, 2, &ok).1, 1);
    assert_eq!(tick(&mut state, 24 * HOUR + 30 * MINUTE, 2, &ok).1, 0);
    // A person's request sends at once, the same or not.
    let sent = RefCell::new(0);
    let now = 24 * HOUR + 31 * MINUTE;
    let outcome = step(
        &mut state,
        now,
        true,
        0.0,
        || Ok(snapshot(2, now)),
        |_| {
            *sent.borrow_mut() += 1;
            Ok(Sent::Accepted)
        },
    );
    assert_eq!(
        (outcome, sent.into_inner()),
        (Outcome::Sent { slim: false }, 1)
    );
    // The decisions' fields never moved.
    assert_eq!(
        State {
            inventory: super::super::state::InventoryState::default(),
            ..state
        },
        State::default()
    );
}

#[test]
fn an_inventory_refusal_never_pauses_decisions() {
    let refused = |status: u16| Sent::Refused {
        why: http_error(status),
    };
    // A refusal, a failure that may pass, one too large even without its
    // config files: the inventory waits; the decisions do not.
    for (answer, wait) in [
        (refused(404), 24 * HOUR),
        (refused(403), 24 * HOUR),
        (
            Sent::Retry {
                why: http_error(503),
                retry_after_s: Some(120),
            },
            2 * MINUTE,
        ),
    ] {
        let mut state = State::default();
        let (outcome, sent) = tick(&mut state, 0, 1, &answer);
        assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
        assert_eq!(sent, 1);
        assert_eq!(state.inventory.next_attempt_ms, wait, "{answer:?}");
        assert!(state.inventory.last_error.is_some());
        assert_eq!(state.paused, None, "{answer:?}");
        assert_eq!(state.next_attempt_ms, 0, "{answer:?}");
        assert_eq!(state.failures, 0, "{answer:?}");
        assert!(state.due(1), "decisions still go");
        assert_eq!(
            tick(&mut state, MINUTE, 1, &Sent::Accepted),
            (Outcome::NotDue, 0)
        );
    }
    // Too large: sent again without config files; too large again, it waits
    // for a changed inventory, and decisions go on.
    let mut state = State::default();
    let (outcome, sent) = tick(&mut state, 0, 1, &Sent::TooLarge);
    assert_eq!((outcome, sent), (Outcome::Failed(http_error(413)), 2));
    assert_eq!((state.paused.clone(), state.next_attempt_ms), (None, 0));
    assert_eq!(tick(&mut state, 11 * MINUTE, 1, &Sent::Accepted).1, 0);
    assert_eq!(
        tick(&mut state, 22 * MINUTE, 2, &Sent::Accepted),
        (Outcome::Sent { slim: false }, 1)
    );
    // Too large with config files, accepted without them.
    let mut state = State::default();
    let answers = RefCell::new(vec![Sent::Accepted, Sent::TooLarge]);
    let outcome = step(
        &mut state,
        0,
        false,
        0.0,
        || Ok(snapshot(1, 0)),
        |_| Ok(answers.borrow_mut().pop().unwrap()),
    );
    assert_eq!(outcome, Outcome::Sent { slim: true });
    assert_eq!(state.inventory.last_error, None);
    // Only a 401, the token refused, pauses the sink, as it would for
    // decisions.
    let mut state = State::default();
    let (outcome, _) = tick(&mut state, 0, 1, &refused(UNAUTHORIZED));
    assert_eq!(outcome, Outcome::Failed(http_error(UNAUTHORIZED)));
    assert_eq!(state.paused, Some(http_error(UNAUTHORIZED)));
    // A snapshot that cannot be collected is a failure of its own too.
    let mut state = State::default();
    let outcome = step(
        &mut state,
        0,
        false,
        0.0,
        || anyhow::bail!("unreadable"),
        |_| Ok(Sent::Accepted),
    );
    assert_eq!(outcome, Outcome::Failed("unreadable".to_owned()));
    assert_eq!((state.paused, state.next_attempt_ms), (None, 0));
}

/// The same inventory read at another time has the same digest; a changed
/// one does not.
#[test]
fn the_digest_leaves_out_when_the_inventory_was_read() {
    let first = digest(&snapshot(1, 1)).unwrap();
    assert_eq!(first, digest(&snapshot(1, 99)).unwrap());
    assert_ne!(first, digest(&snapshot(2, 1)).unwrap());
}

#[test]
fn calls_alone_do_not_change_the_digest() {
    // The log grows with every call; the inventory is the same until
    // something installed or pinned changes.
    let quiet = digest(&with_events(1, 1, 10)).unwrap();
    assert_eq!(quiet, digest(&with_events(1, 1, 5_000)).unwrap());
}
