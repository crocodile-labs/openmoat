//! Several writers on one audit database at once, as parallel tool calls run
//! several `openmoat guard` processes: each waits its turn for the write lock
//! and records its call, the chain stays one chain, and a failure names the
//! step it happened at.

use std::path::Path;
use std::sync::{Arc, Barrier, mpsc};
use std::time::{Duration, Instant};

use openmoat_core::{Action, Verdict};

use super::*;

/// Writers that run at once in each test.
const WRITERS: usize = 8;

fn shell(command: &str) -> Action {
    Action::Shell {
        command: command.into(),
    }
}

/// One guard call: its own connection, opened as the guard opens it, then one
/// event recorded.
fn guard_call(path: &Path, writer: usize, call: usize) -> Result<EventId, StoreError> {
    let d = decision(Verdict::Allow, "dev-shell", "ok");
    let a = shell(&format!("echo {writer}-{call}"));
    Store::open_existing(path)?
        .with_chain_key(key())
        .record(&sample(&d, &a))
}

/// The whole log verifies, keyed, with `events` events.
fn assert_one_chain(path: &Path, events: u64) {
    let store = Store::open_read_only(path).unwrap().with_chain_key(key());
    assert_eq!(store.count().unwrap(), events);
    let report = store.verify_chain().unwrap();
    assert!(report.broken.is_none(), "{:?}", report.broken);
    assert_eq!(report.events, events);
    assert_eq!(report.keyed, events);
}

/// Hold the write lock of `path` on a connection of its own from when this
/// returns until `held` has passed, as a guard recording its call does.
fn hold_write_lock(path: &Path, held: Duration) -> std::thread::JoinHandle<()> {
    let path = path.to_owned();
    let (locked, taken) = mpsc::channel();
    let holder = std::thread::spawn(move || {
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        locked.send(()).unwrap();
        std::thread::sleep(held);
        conn.execute_batch("COMMIT").unwrap();
    });
    taken.recv().unwrap();
    holder
}

/// Writers that each open their own connection for every call, all at once
/// and while another connection holds the write lock at the start, all
/// record every call: none gives up on a lock that is only busy, and the
/// events form one chain.
#[test]
fn concurrent_writers_each_on_its_own_connection_record_one_chain() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("audit.db");
    Store::open(&path).unwrap();
    let calls = 12;
    let start = Arc::new(Barrier::new(WRITERS));
    let holder = hold_write_lock(&path, Duration::from_millis(300));
    std::thread::scope(|scope| {
        let writers: Vec<_> = (0..WRITERS)
            .map(|writer| {
                let (path, start) = (&path, Arc::clone(&start));
                scope.spawn(move || {
                    start.wait();
                    for call in 0..calls {
                        if let Err(error) = guard_call(path, writer, call) {
                            panic!("writer {writer}, call {call}: {error}");
                        }
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
    });
    holder.join().unwrap();
    assert_one_chain(&path, u64::try_from(WRITERS * calls).unwrap());
}

/// Writers that create the log together, as the first calls on a machine may:
/// each one's switch of the new file to WAL mode waits for the others instead
/// of failing.
#[test]
fn writers_creating_the_log_together_all_record() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("audit.db");
    let start = Arc::new(Barrier::new(WRITERS));
    std::thread::scope(|scope| {
        let writers: Vec<_> = (0..WRITERS)
            .map(|writer| {
                let (path, start) = (&path, Arc::clone(&start));
                scope.spawn(move || {
                    start.wait();
                    let d = decision(Verdict::Allow, "dev-shell", "ok");
                    let a = shell(&format!("echo {writer}"));
                    let recorded = Store::open(path)
                        .map(|store| store.with_chain_key(key()))
                        .and_then(|store| store.record(&sample(&d, &a)));
                    if let Err(error) = recorded {
                        panic!("writer {writer}: {error}");
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
    });
    assert_one_chain(&path, u64::try_from(WRITERS).unwrap());
}

/// The race above, made certain: a new database (not yet in WAL mode) whose
/// write lock another connection holds. `SQLite` refuses the switch to WAL at
/// once there, without its busy handler; the open waits for the lock and
/// succeeds once it is free.
#[test]
fn switching_a_new_log_to_wal_waits_for_a_held_lock() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("audit.db");
    let held = Duration::from_millis(300);
    let holder = hold_write_lock(&path, held);
    let started = Instant::now();
    let store = match Store::open(&path) {
        Ok(store) => store,
        Err(error) => panic!("opening while the lock is held: {error}"),
    };
    let waited = started.elapsed();
    holder.join().unwrap();
    let mode: String = store
        .conn
        .pragma_query_value(None, "journal_mode", |r| r.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    assert!(
        waited >= held / 2,
        "the open waited for the lock, it did not race past it: {waited:?}"
    );
}

/// A log already in WAL mode opens at once while another connection holds
/// its write lock: setting the connection up and checking the schema only
/// read, so a guard's open never queues behind another guard's record.
#[test]
fn opening_a_log_in_wal_mode_does_not_wait_for_the_write_lock() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("audit.db");
    Store::open(&path).unwrap();
    // Held longer than the open is given, so an open that needed the write
    // lock would still be waiting for it.
    let holder = hold_write_lock(&path, Duration::from_millis(BUSY_TIMEOUT_MS * 3 / 4));
    let started = Instant::now();
    let opened = Store::open_existing(&path).map(|_| ());
    let waited = started.elapsed();
    assert!(opened.is_ok(), "{opened:?}");
    assert!(
        waited < Duration::from_millis(BUSY_TIMEOUT_MS / 2),
        "waited {waited:?}"
    );
    holder.join().unwrap();
}

/// A record refused the write lock names the step it failed at, so a log
/// that was locked too long says so, and where.
#[test]
fn a_record_refused_the_write_lock_names_the_begin_step() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("audit.db");
    let store = Store::open(&path).unwrap().with_chain_key(key());
    let holder = hold_write_lock(&path, Duration::from_millis(300));
    // Not waiting stands for a wait that ran out, without spending it.
    store
        .lock_waits
        .store(false, std::sync::atomic::Ordering::Relaxed);
    let d = decision(Verdict::Allow, "dev-shell", "ok");
    let a = shell("ls");
    let error = store.record(&sample(&d, &a)).unwrap_err();
    holder.join().unwrap();
    assert!(
        matches!(
            error,
            StoreError::At {
                step: Step::Begin,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(error.is_busy(), "{error:?}");
    let message = error.to_string();
    assert!(
        message.starts_with("audit database (begin): ") && message.contains("locked"),
        "{message}"
    );
    // Nothing was written, and the same handle records once the lock is free.
    store
        .lock_waits
        .store(true, std::sync::atomic::Ordering::Relaxed);
    store.record(&sample(&d, &a)).unwrap();
    assert_one_chain(&path, 1);
}

/// Opening a log that is not there names the open step.
#[test]
fn opening_a_missing_log_names_the_open_step() {
    let dir = tempfile::tempdir().unwrap();
    let error = Store::open_existing(&dir.path().join("audit.db")).unwrap_err();
    assert!(
        matches!(
            error,
            StoreError::At {
                step: Step::Open,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(!error.is_busy());
    assert!(
        error.to_string().starts_with("audit database (open): "),
        "{error}"
    );
}

#[test]
fn every_step_has_its_name() {
    let names: Vec<String> = [
        Step::Open,
        Step::Pragma,
        Step::Migrate,
        Step::Begin,
        Step::ChainHead,
        Step::Append,
        Step::Commit,
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        names,
        [
            "open",
            "pragma",
            "migrate",
            "begin",
            "chain head",
            "append",
            "commit"
        ]
    );
}
