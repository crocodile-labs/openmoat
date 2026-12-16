//! The event query for each schema version, and [`row_to_event`], which reads its rows:
//! a column the database does not have yet is selected as `NULL`, so every
//! row decodes the same way.

use openmoat_core::{Action, Verdict};

use super::{Event, EventId, Store, phases, push_commits};

const SELECT_PUSH_COMMITS: &str = "SELECT id, ts_ms, host, session_id, call_id, cwd, tool, action, verdict, rules, reasons, latency_us, prev_hash, hash, phases_us, push_commits FROM events";
const SELECT_PHASES: &str = "SELECT id, ts_ms, host, session_id, call_id, cwd, tool, action, verdict, rules, reasons, latency_us, prev_hash, hash, phases_us, NULL FROM events";
const SELECT_CHAINED: &str = "SELECT id, ts_ms, host, session_id, call_id, cwd, tool, action, verdict, rules, reasons, latency_us, prev_hash, hash, NULL, NULL FROM events";
const SELECT_UNCHAINED: &str = "SELECT id, ts_ms, host, session_id, call_id, cwd, tool, action, verdict, rules, reasons, latency_us, NULL, NULL, NULL, NULL FROM events";

impl Store {
    /// The event query for this database's schema, for [`super::row_to_event`].
    pub(crate) fn select(&self) -> &'static str {
        if self.push_commits() {
            SELECT_PUSH_COMMITS
        } else if self.phases() {
            SELECT_PHASES
        } else if self.chained() {
            SELECT_CHAINED
        } else {
            SELECT_UNCHAINED
        }
    }
}

pub(crate) fn row_to_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<Event> {
    fn decode<T: serde::de::DeserializeOwned>(
        row: &rusqlite::Row<'_>,
        index: usize,
    ) -> rusqlite::Result<T> {
        let text: String = row.get(index)?;
        serde_json::from_str(&text).map_err(|e| json_error(e, row))
    }
    // A row whose action cell cannot be decoded (corrupt or hand-edited) still
    // reports its verdict, rules and reasons instead of failing the whole
    // query, and says that its action is unreadable.
    let decoded: Result<Option<Action>, _> = decode(row, 7);
    let action_unreadable = decoded.is_err();
    let verdict_text: String = row.get(8)?;
    let verdict = verdict_text.parse::<Verdict>().map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(Event {
        id: EventId(row.get(0)?),
        ts_ms: row.get(1)?,
        host: row.get(2)?,
        session_id: row.get(3)?,
        call_id: row.get(4)?,
        cwd: row.get(5)?,
        tool: row.get(6)?,
        action: decoded.unwrap_or(None),
        action_unreadable,
        verdict,
        rules: decode(row, 9)?,
        reasons: decode(row, 10)?,
        latency_us: row.get(11)?,
        prev_hash: row.get(12)?,
        hash: row.get(13)?,
        phases_us: phases::decode(row.get::<_, Option<String>>(14)?.as_deref()),
        push: push_commits::decode(row.get::<_, Option<String>>(15)?.as_deref()),
    })
}

fn json_error(e: serde_json::Error, row: &rusqlite::Row<'_>) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        row.as_ref().column_count(),
        rusqlite::types::Type::Text,
        Box::new(e),
    )
}
