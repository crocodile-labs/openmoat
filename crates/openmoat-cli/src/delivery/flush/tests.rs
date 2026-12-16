use std::cell::RefCell;

use openmoat_core::Action;

use super::*;

fn record(store: &Store, command: &str) {
    let decision = Decision::single(Verdict::Allow, "dev-shell", "ok");
    let action = Action::Shell {
        command: command.to_owned(),
    };
    store
        .record(&NewEvent {
            host: "some-agent",
            session_id: "s1",
            call_id: None,
            cwd: None,
            tool: "Bash",
            action: Some(&action),
            decision: &decision,
            latency_us: 1,
        })
        .unwrap();
}

/// A sink that answers `413` to any request holding the event `BIG`, alone
/// or not: it gets the events before and after it, a gap for it, and is
/// never paused.
#[test]
fn an_event_a_sink_refuses_as_too_large_is_skipped_not_a_pause() {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    let config = super::super::config::parse(
        "version: 1\nmachine: m\nstart: all\nsinks:\n  - id: c\n    otlp: \
         http://127.0.0.1:9/v1/logs\n",
        &home,
    )
    .unwrap();
    let store = Store::open_in_memory().unwrap();
    for command in ["echo one", "echo BIG", "echo three"] {
        record(&store, command);
    }
    let known = KnownSecrets::default();
    let sinking = Sinking {
        store: &store,
        config: &config,
        sink: &config.sinks[0],
        known: &known,
    };
    let delivered = RefCell::new(Vec::new());
    let gaps_sent = RefCell::new(Vec::new());
    let send = |records: &[Delivered], gaps: &[Gap], _now: i64| {
        if records.iter().any(|r| r.action.to_string().contains("BIG")) {
            return Ok(Sent::TooLarge);
        }
        delivered
            .borrow_mut()
            .extend(records.iter().map(|r| r.action.to_string()));
        gaps_sent.borrow_mut().extend(gaps.iter().cloned());
        Ok(Sent::Accepted)
    };
    let mut state = State {
        cursor: Some(EventId(0)),
        ..State::default()
    };
    let mut run = SinkRun::default();
    let path = dir.path().join("c.json");
    sinking
        .drain(&mut state, &mut run, &path, || true, send)
        .unwrap();
    assert_eq!(state.paused, None, "{state:?}");
    assert_eq!((run.skipped, state.skipped), (1, 1), "{run:?}");
    let delivered = delivered.into_inner();
    assert!(
        delivered.iter().any(|a| a.contains("echo one")),
        "{delivered:?}"
    );
    assert!(
        delivered.iter().any(|a| a.contains("echo three")),
        "{delivered:?}"
    );
    assert!(
        !delivered.iter().any(|a| a.contains("BIG")),
        "{delivered:?}"
    );
    let gaps = gaps_sent.into_inner();
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert_eq!((gaps[0].reason, gaps[0].count), (GapReason::TooLarge, 1));
    assert_eq!(state.gaps, Vec::new(), "the gap was accepted");
    let rules: Vec<String> = store
        .export_after(EventId(0), 10)
        .unwrap()
        .iter()
        .map(|e| e.rules.get().to_owned())
        .collect();
    assert!(
        rules.iter().any(|r| r.contains(AUDIT_DELIVERY_TOO_LARGE)),
        "{rules:?}"
    );
}

/// A sink that refuses (`401`): one request, the cursor where it was, and
/// no run no person asked for tries again within the hour. After the
/// hour one run tries once; refused again, it waits another hour. A
/// person's flush tries at once and lifts the pause; an accepted request
/// moves the cursor and clears it.
#[test]
fn a_refusing_sink_tries_once_an_hour_and_a_person_s_flush_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    let config = super::super::config::parse(
        "version: 1\nmachine: m\nstart: all\nsinks:\n  - id: c\n    otlp: \
         http://127.0.0.1:9/v1/logs\n",
        &home,
    )
    .unwrap();
    let store = Store::open_in_memory().unwrap();
    record(&store, "echo one");
    let known = KnownSecrets::default();
    let sinking = Sinking {
        store: &store,
        config: &config,
        sink: &config.sinks[0],
        known: &known,
    };
    let requests = RefCell::new(0u32);
    let refusing = |_: &[Delivered], _: &[Gap], _now: i64| {
        *requests.borrow_mut() += 1;
        Ok(Sent::Refused {
            why: "HTTP 401".to_owned(),
        })
    };
    let mut state = State {
        cursor: Some(EventId(0)),
        ..State::default()
    };
    let path = dir.path().join("c.json");
    let mut run = SinkRun::default();
    sinking
        .drain(&mut state, &mut run, &path, || true, refusing)
        .unwrap();
    assert_eq!(*requests.borrow(), 1, "one request, then the pause");
    assert_eq!(state.cursor, Some(EventId(0)), "a refusal moves nothing");
    assert_eq!(state.paused.as_deref(), Some("HTTP 401"));
    assert_eq!(run.stopped.as_deref(), Some("HTTP 401"));
    let resume = state.next_attempt_ms;
    let hour = i64::try_from(super::super::state::PAUSE_WAIT.as_millis()).unwrap();
    assert!(resume >= time::now_ms() + hour - 60_000, "{state:?}");
    // Background runs within the hour: none tries, none sends.
    for at in [resume - hour / 2, resume - 1] {
        assert!(!may_try(&mut state, at, false), "{at}");
    }
    assert_eq!(*requests.borrow(), 1);
    assert_eq!(state.paused.as_deref(), Some("HTTP 401"), "still shown");
    // The hour is over: one run tries once, and is refused again.
    assert!(may_try(&mut state, resume, false));
    sinking
        .drain(
            &mut state,
            &mut SinkRun::default(),
            &path,
            || true,
            refusing,
        )
        .unwrap();
    assert_eq!(*requests.borrow(), 2);
    // `drain` reads the real clock: the new pause is an hour from the
    // refusal, and nothing tries before it is over.
    let again = state.next_attempt_ms;
    assert!(again >= time::now_ms() + hour - 60_000, "{state:?}");
    assert!(!may_try(&mut state, again - 1, false));
    assert_eq!(*requests.borrow(), 2);
    assert_eq!(state.cursor, Some(EventId(0)));
    // A person's flush: at once, the pause lifted, the events sent.
    assert!(may_try(&mut state, again - 1, true));
    assert_eq!(state.paused, None);
    let accepting = |_: &[Delivered], _: &[Gap], _now: i64| Ok(Sent::Accepted);
    let mut run = SinkRun::default();
    sinking
        .drain(&mut state, &mut run, &path, || true, accepting)
        .unwrap();
    assert_eq!(run.delivered, 1);
    assert_eq!(state.cursor, Some(EventId(1)));
    assert_eq!((state.paused.clone(), state.next_attempt_ms), (None, 0));
}

/// A collector that accepts every request but rejects one record of each
/// (`partial_success`), echoing the sink's token: the cursor moves on,
/// the loss is recorded once, masked, and sent as a gap; its own row
/// rejected again is counted, not recorded again, so the run ends.
#[test]
fn records_a_collector_rejects_are_recorded_once_and_sent_as_a_gap() {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    let config = super::super::config::parse(
        "version: 1\nmachine: m\nstart: all\nsinks:\n  - id: c\n    otlp: \
         http://127.0.0.1:9/v1/logs\n",
        &home,
    )
    .unwrap();
    let store = Store::open_in_memory().unwrap();
    for command in ["echo one", "echo two"] {
        record(&store, command);
    }
    // Matches no built-in pattern: only the sink's own values mask it.
    let token = format!("collector{}token{}", "-plain-", 777);
    let known = KnownSecrets::new([token.as_str()]).unwrap();
    let sinking = Sinking {
        store: &store,
        config: &config,
        sink: &config.sinks[0],
        known: &known,
    };
    let requests = RefCell::new(Vec::new());
    let send = |records: &[Delivered], gaps: &[Gap], _now: i64| {
        let hosts: Vec<String> = records.iter().map(|r| r.host.clone()).collect();
        requests.borrow_mut().push((hosts, gaps.to_vec()));
        Ok(Sent::Partial(delivery::Rejected {
            count: 1,
            message: format!("record too old\nAuthorization: Bearer {token}"),
        }))
    };
    let mut state = State {
        cursor: Some(EventId(0)),
        ..State::default()
    };
    let mut run = SinkRun::default();
    let path = dir.path().join("c.json");
    sinking
        .drain(&mut state, &mut run, &path, || true, send)
        .unwrap();
    let requests = requests.into_inner();
    // The events; the row of the loss with its gap; the gap of that row.
    assert_eq!(requests.len(), 3, "{requests:?}");
    assert_eq!(requests[0].0, ["some-agent", "some-agent"]);
    assert_eq!(requests[1].0, [DELIVERY_HOST]);
    assert_eq!(requests[1].1.len(), 1);
    assert_eq!(
        (requests[1].1[0].reason, requests[1].1[0].count),
        (GapReason::Rejected, 1)
    );
    assert_eq!(
        (requests[1].1[0].first, requests[1].1[0].last),
        (EventId(1), EventId(2))
    );
    assert!(requests[2].0.is_empty(), "{requests:?}");
    assert_eq!(state.cursor, Some(EventId(3)), "{state:?}");
    assert_eq!((state.delivered, state.skipped, run.skipped), (1, 2, 2));
    assert_eq!(state.paused, None);
    let events = store.export_after(EventId(0), 10).unwrap();
    let partial: Vec<String> = events
        .iter()
        .filter(|e| e.rules.get().contains(AUDIT_DELIVERY_PARTIAL))
        .map(|e| e.reasons.get().to_owned())
        .collect();
    assert_eq!(partial.len(), 1, "{partial:?}");
    assert!(partial[0].contains("record too old"), "{partial:?}");
    assert!(!partial[0].contains(&token), "{partial:?}");
    assert!(!partial[0].contains('\n'), "{partial:?}");
    let last_error = state.last_error.unwrap_or_default();
    assert!(!last_error.contains(&token), "{last_error}");
}
