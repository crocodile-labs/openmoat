//! How each held call was answered on the machine (ADR-169): the table
//! `held_answers` of version 17, one row beside the event `openmoat approvals
//! listen` records when a person answers a held call, or when it expires
//! unanswered. Cloud's `answers` group is built from these rows.
//!
//! A row holds the request's id, the channel's registered name, the outcome,
//! when the call was held and the rules that held it; never who answered.
//! The event it belongs to gives the time of the answer. Written in the
//! event's own transaction, so there is never a row without its event, and
//! outside the hash chain, as the package marks are (`package.rs`).

use rusqlite::{Transaction, params};

use super::{EventId, Store, StoreError, schema};

/// The longest request id or channel name kept; a longer one is cut.
const MAX_TEXT: usize = 64;
/// The most rule ids kept for one answer.
const MAX_RULES: usize = 16;

/// What became of a held call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldOutcome {
    /// A person approved it.
    Approved,
    /// A person denied it.
    Denied,
    /// Nobody answered before it expired.
    Expired,
}

impl HeldOutcome {
    fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Denied => "denied",
            Self::Expired => "expired",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "approved" => Some(Self::Approved),
            "denied" => Some(Self::Denied),
            "expired" => Some(Self::Expired),
            _ => None,
        }
    }
}

/// One held call's answer, as recorded beside its event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldAnswer {
    /// The request's id, as the machine's approval files hold it.
    pub request_id: String,
    /// The channel's registered name (`telegram`).
    pub channel: String,
    /// Approved, denied or expired.
    pub outcome: HeldOutcome,
    /// When the call was held, in milliseconds since 1970.
    pub held_ms: i64,
    /// The rules that held the call.
    pub rules: Vec<String>,
}

fn capped(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

impl Store {
    /// This handle, recording `answer` beside every event it records from now
    /// on: a handle made for the one event of one answer.
    #[must_use]
    pub fn with_held_answer(self, answer: HeldAnswer) -> Self {
        Self {
            held: Some(Box::new(answer)),
            ..self
        }
    }

    /// The schema has the held answers table (version 17).
    pub(super) fn held_answers(&self) -> bool {
        self.version >= schema::HELD_ANSWERS_VERSION
    }

    /// The answers recorded beside events after `after` and at most `upto`,
    /// oldest first, each with its event's id and time; none on a log older
    /// than version 17. A row that does not read is left out.
    pub fn held_answers_between(
        &self,
        after: EventId,
        upto: EventId,
    ) -> Result<Vec<(EventId, i64, HeldAnswer)>, StoreError> {
        if !self.held_answers() {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT h.event_id, e.ts_ms, h.request_id, h.channel, h.outcome, h.held_ms, h.rules
             FROM held_answers h JOIN events e ON e.id = h.event_id
             WHERE h.event_id > ?1 AND h.event_id <= ?2 ORDER BY h.event_id",
        )?;
        let rows = stmt.query_map(params![after.0, upto.0], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, String>(6)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, ts_ms, request_id, channel, outcome, held_ms, rules) = row?;
            let (Some(outcome), Ok(rules)) = (
                HeldOutcome::parse(&outcome),
                serde_json::from_str::<Vec<String>>(&rules),
            ) else {
                continue;
            };
            out.push((
                EventId(id),
                ts_ms,
                HeldAnswer {
                    request_id,
                    channel,
                    outcome,
                    held_ms,
                    rules,
                },
            ));
        }
        Ok(out)
    }
}

/// Record `answer` beside the event `id`, in `tx`.
pub(super) fn mark(tx: &Transaction<'_>, id: i64, answer: &HeldAnswer) -> Result<(), StoreError> {
    let rules: Vec<String> = answer
        .rules
        .iter()
        .take(MAX_RULES)
        .map(|r| capped(r))
        .collect();
    tx.execute(
        "INSERT INTO held_answers (event_id, request_id, channel, outcome, held_ms, rules)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            id,
            capped(&answer.request_id),
            capped(&answer.channel),
            answer.outcome.as_str(),
            answer.held_ms,
            serde_json::to_string(&rules)?,
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use openmoat_core::{Decision, Verdict};

    use super::*;
    use crate::NewEvent;

    fn record(store: &Store) -> EventId {
        store
            .record(&NewEvent {
                host: "claude-code",
                session_id: "s",
                call_id: None,
                cwd: None,
                tool: "approval",
                action: None,
                decision: &Decision::single(Verdict::Allow, "remote-approved", "approved"),
                latency_us: 0,
            })
            .unwrap()
    }

    fn answer(outcome: HeldOutcome) -> HeldAnswer {
        HeldAnswer {
            request_id: "ab".repeat(16),
            channel: "telegram".to_owned(),
            outcome,
            held_ms: 1_000,
            rules: vec!["network-review".to_owned()],
        }
    }

    #[test]
    fn an_answer_is_recorded_beside_its_event_and_read_back() {
        let store = Store::open_in_memory().unwrap();
        let plain = record(&store);
        let store = store.with_held_answer(answer(HeldOutcome::Approved));
        let held = record(&store);
        let rows = store.held_answers_between(EventId(0), held).unwrap();
        assert_eq!(rows.len(), 1, "the plain event has none");
        assert_eq!(rows[0].0, held);
        assert_eq!(rows[0].2, answer(HeldOutcome::Approved));
        assert_eq!(store.held_answers_between(plain, plain).unwrap(), vec![]);
        assert!(store.verify_chain().unwrap().broken.is_none());
    }

    #[test]
    fn long_texts_are_cut_and_unreadable_rows_skipped() {
        let mut long = answer(HeldOutcome::Expired);
        long.request_id = "x".repeat(500);
        long.rules = (0..40).map(|n| format!("rule-{n}")).collect();
        let store = Store::open_in_memory().unwrap().with_held_answer(long);
        let id = record(&store);
        let rows = store.held_answers_between(EventId(0), id).unwrap();
        assert_eq!(rows[0].2.request_id.len(), MAX_TEXT);
        assert_eq!(rows[0].2.rules.len(), MAX_RULES);
        store
            .conn
            .execute("UPDATE held_answers SET outcome = 'maybe'", [])
            .unwrap();
        assert_eq!(store.held_answers_between(EventId(0), id).unwrap(), vec![]);
    }

    /// A log an older build wrote has no table: read as it is, none; the
    /// upgrade adds it.
    #[test]
    fn a_log_from_before_version_17_has_no_answers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.db");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            schema::create_at(&conn, schema::HELD_ANSWERS_VERSION - 1).unwrap();
        }
        let old = Store::open_read_only(&path).unwrap();
        assert!(!old.held_answers());
        assert_eq!(
            old.held_answers_between(EventId(0), EventId(9)).unwrap(),
            vec![]
        );
        drop(old);
        let store = Store::open(&path).unwrap();
        assert!(store.held_answers());
    }
}
