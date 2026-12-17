//! What the event of a session's start or end says of that edge (ADR-167):
//! start or end, why, and whether the session runs under `openmoat run` or in
//! strict mode. One row of version 16's `session_marks` per such event,
//! written in the event's own transaction; the Cloud sink reads them to send
//! the `sessions` group (ADR-153 decision 4).
//!
//! A mark holds closed lists and booleans only: the host's own reason string
//! is mapped to a [`SessionCause`] before it gets here, never stored.

use std::collections::HashMap;

use openmoat_protocol::session::{SessionCause, SessionEdge};
use rusqlite::{Transaction, params};
use serde::{Deserialize, Serialize};

use super::{EventId, Store, StoreError, schema};

/// A session's start or end, as its event records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMark {
    /// Start or end.
    pub edge: SessionEdge,
    /// Why, as the closed list says it.
    pub cause: SessionCause,
    /// The session's calls come through `openmoat run` (ADR-028).
    pub under_run: bool,
    /// `sandbox.strict` is in force (ADR-149).
    pub strict: bool,
}

impl Store {
    /// This handle, marking the events it records from now on as `mark`'s
    /// edge; `None` marks nothing.
    #[must_use]
    pub fn with_session_mark(self, mark: Option<SessionMark>) -> Self {
        Self {
            session_mark: mark,
            ..self
        }
    }

    /// The marks of the events after `after`, up to `upto`, by event. A
    /// database older than version 16 has none; a mark that does not read
    /// (a newer build's cause) is left out, as an unmarked event.
    pub fn session_marks(
        &self,
        after: EventId,
        upto: EventId,
    ) -> Result<HashMap<EventId, SessionMark>, StoreError> {
        if self.version < schema::SESSION_MARKS_VERSION {
            return Ok(HashMap::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT event_id, mark FROM session_marks WHERE event_id > ?1 AND event_id <= ?2",
        )?;
        let rows = stmt.query_map(params![after.0, upto.0], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut marks = HashMap::new();
        for row in rows {
            let (id, cell) = row?;
            if let Ok(mark) = serde_json::from_str(&cell) {
                marks.insert(EventId(id), mark);
            }
        }
        Ok(marks)
    }
}

/// Mark the event `id`, recorded in `tx`, with `mark`.
pub(super) fn mark(tx: &Transaction<'_>, id: i64, mark: SessionMark) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO session_marks (event_id, mark) VALUES (?1, ?2)",
        params![id, serde_json::to_string(&mark)?],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use openmoat_core::{Decision, Verdict};
    use rusqlite::Connection;

    use super::*;
    use crate::NewEvent;

    fn record(store: &Store) -> EventId {
        let decision = Decision::new(Verdict::Allow);
        store
            .record(&NewEvent {
                host: "h",
                session_id: "s",
                call_id: None,
                cwd: None,
                tool: "SessionStart",
                action: None,
                decision: &decision,
                latency_us: 1,
            })
            .unwrap()
    }

    #[test]
    fn a_marked_event_reads_back_with_its_mark_and_others_with_none() {
        let start = SessionMark {
            edge: SessionEdge::Start,
            cause: SessionCause::Resume,
            under_run: true,
            strict: false,
        };
        let store = Store::open_in_memory().unwrap();
        let plain = record(&store);
        let store = store.with_session_mark(Some(start));
        let marked = record(&store);
        let marks = store.session_marks(EventId(0), marked).unwrap();
        assert_eq!(marks.get(&marked), Some(&start));
        assert_eq!(marks.get(&plain), None);
        assert!(store.session_marks(marked, marked).unwrap().is_empty());
    }

    #[test]
    fn a_log_from_before_version_16_gains_the_table_and_reads_no_marks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.db");
        schema::create_at(&Connection::open(&path).unwrap(), 15).unwrap();
        let old = Store::open_read_only(&path).unwrap();
        assert!(
            old.session_marks(EventId(0), EventId(i64::MAX))
                .unwrap()
                .is_empty()
        );
        let upgraded = Store::open(&path).unwrap();
        assert!(
            upgraded
                .session_marks(EventId(0), EventId(i64::MAX))
                .unwrap()
                .is_empty()
        );
    }
}
