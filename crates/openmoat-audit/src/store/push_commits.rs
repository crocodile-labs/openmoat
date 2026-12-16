//! The commit ids a `git push` sent, recorded with the call's event as
//! `push.commits` (ADR-165 §5): the column `push_commits` of version 15. Full
//! commit ids only, never a file, a message or anything else of the commits,
//! at most [`MAX_PUSH_COMMITS`] per push.
//!
//! The column is outside the hash chain and the audit key's MAC, as
//! `phases_us` is (`phases.rs`): adding it leaves every chain and export as it
//! was. A row from before version 15, or of a call that pushed nothing, has none.

use serde::{Deserialize, Serialize};

use super::{Store, schema};

/// The most commit ids recorded for one call; the push check reads no more.
pub const MAX_PUSH_COMMITS: usize = 256;

/// The lengths of a full commit id: SHA-1 and SHA-256 repositories.
const ID_LENGTHS: [usize; 2] = [40, 64];

/// What a push sent, as an event carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Push {
    /// The full ids of the commits the push sent, as git listed them.
    pub commits: Vec<String>,
}

impl Store {
    /// This handle, recording `commits` (the ids a push sent) with every event
    /// it records from now on. Anything but a full lowercase hex commit id is
    /// dropped, and only the first [`MAX_PUSH_COMMITS`] are kept.
    #[must_use]
    pub fn with_push_commits(self, commits: &[String]) -> Self {
        let kept: Vec<String> = commits
            .iter()
            .filter(|id| is_commit_id(id))
            .take(MAX_PUSH_COMMITS)
            .cloned()
            .collect();
        Self {
            push_commits: (!kept.is_empty())
                .then(|| serde_json::to_string(&kept).ok())
                .flatten()
                .map(String::into_boxed_str),
            ..self
        }
    }

    /// The schema has the `push_commits` column (version 15).
    pub(super) fn push_commits(&self) -> bool {
        self.version >= schema::PUSH_COMMITS_VERSION
    }

    /// The `push_commits` cell this handle writes with an event.
    pub(super) fn push_commits_cell(&self) -> Option<String> {
        self.push_commits.as_deref().map(str::to_owned)
    }
}

fn is_commit_id(id: &str) -> bool {
    ID_LENGTHS.contains(&id.len()) && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What a `push_commits` cell holds; `None` for none, or for a cell that
/// cannot be read (a bad cell does not fail the query).
pub(super) fn decode(cell: Option<&str>) -> Option<Push> {
    let commits: Vec<String> = serde_json::from_str(cell?).ok()?;
    let readable = commits.iter().all(|id| is_commit_id(id));
    (readable && !commits.is_empty()).then_some(Push { commits })
}

#[cfg(test)]
mod tests {
    use openmoat_core::{Decision, Verdict};

    use super::*;
    use crate::NewEvent;

    fn record(store: &Store) -> crate::EventId {
        let decision = Decision::new(Verdict::Allow);
        store
            .record(&NewEvent {
                host: "h",
                session_id: "s",
                call_id: None,
                cwd: None,
                tool: "Bash",
                action: None,
                decision: &decision,
                latency_us: 900,
            })
            .unwrap()
    }

    fn id(n: usize) -> String {
        format!("{n:040x}")
    }

    #[test]
    fn the_ids_are_recorded_capped_and_read_back_as_push_commits() {
        let mut ids: Vec<String> = (1..=MAX_PUSH_COMMITS + 10).map(id).collect();
        ids.insert(1, "not-a-commit".to_owned());
        let store = Store::open_in_memory().unwrap().with_push_commits(&ids);
        let event = store.get(record(&store)).unwrap().unwrap();
        let commits = event.push.clone().unwrap().commits;
        assert_eq!(commits.len(), MAX_PUSH_COMMITS);
        assert_eq!(commits[..2], [id(1), id(2)]);
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["push"]["commits"][0], id(1));
        assert!(store.verify_chain().unwrap().broken.is_none());
    }

    #[test]
    fn a_call_without_a_push_has_none() {
        let store = Store::open_in_memory().unwrap().with_push_commits(&[]);
        let event = store.get(record(&store)).unwrap().unwrap();
        assert_eq!(event.push, None);
        assert!(serde_json::to_value(&event).unwrap().get("push").is_none());
    }

    /// A log an older build wrote has no `push_commits`: read as it is, and
    /// after the upgrade adds the column its rows still have none.
    #[test]
    fn rows_from_before_version_15_have_no_commits() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.db");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            schema::create_at(&conn, schema::PUSH_COMMITS_VERSION - 1).unwrap();
            conn.execute(
                "INSERT INTO events (ts_ms, host, session_id, tool, action, verdict, rules,
                                     reasons, latency_us, mac)
                 VALUES (1, 'h', 's', 'Bash', 'null', 'allow', '[]', '[]', 5, 'm')",
                [],
            )
            .unwrap();
        }
        let old = Store::open_read_only(&path).unwrap();
        assert!(!old.push_commits());
        assert_eq!(old.session("s").unwrap()[0].push, None);
        drop(old);
        let store = Store::open(&path).unwrap();
        assert!(store.push_commits());
        assert!(schema::has_column(&store.conn, "events", "push_commits").unwrap());
        assert_eq!(store.session("s").unwrap()[0].push, None);
    }
}
