//! Why the audit database could not be used, and the step of opening it or
//! recording an event that failed.

use std::fmt;

use thiserror::Error;

use super::EventId;
#[cfg(doc)]
use crate::ChainKey;
/// A step of opening the audit database or recording an event, named in
/// [`StoreError::At`] so a failure (a lock held past the busy timeout on a
/// busy machine) says where it happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Step {
    /// Opening the database file.
    Open,
    /// Setting the connection up: the busy handler, WAL mode, `synchronous`.
    Pragma,
    /// Bringing the schema to this build's version.
    Migrate,
    /// Taking the write lock (`BEGIN IMMEDIATE`).
    Begin,
    /// Reading the newest event the new one links to.
    ChainHead,
    /// Inserting the event and what goes with its row.
    Append,
    /// Committing the event.
    Commit,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Open => "open",
            Self::Pragma => "pragma",
            Self::Migrate => "migrate",
            Self::Begin => "begin",
            Self::ChainHead => "chain head",
            Self::Append => "append",
            Self::Commit => "commit",
        })
    }
}

/// Why the audit database could not be used. `guard` denies on any of these.
///
/// Messages include their cause, so no variant also exposes it as `source`:
/// a chained report (`{:#}`) would print it twice.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum StoreError {
    /// `SQLite` failed (open, query, constraint).
    #[error("audit database: {0}")]
    Sqlite(rusqlite::Error),
    /// `SQLite` failed at a named step of opening the database or recording
    /// an event.
    #[error("audit database ({step}): {error}")]
    At {
        /// The step that failed.
        step: Step,
        /// What `SQLite` said.
        error: rusqlite::Error,
    },
    /// The database was written by a newer `moat`.
    #[error(
        "audit database schema version {found} is newer than this build supports ({supported})"
    )]
    SchemaTooNew {
        /// Schema version in the file.
        found: i64,
        /// Schema version this build supports.
        supported: i64,
    },
    /// A `moat show <id>` argument is not a hex event id.
    #[error("invalid event id `{0}`; expected hex such as 1f")]
    InvalidId(String),
    /// An event could not be encoded for storage.
    #[error("encoding event: {0}")]
    Encode(serde_json::Error),
    /// The database file could not be created or restricted.
    #[error("audit database file: {0}")]
    Io(std::io::Error),
    /// The known secret values are too large to match together (`KnownSecrets`).
    #[error("the known secret values are too large to mask")]
    Secrets,
    /// A cell of an exported event does not decode (verdict, rules or reasons).
    #[error("exported event {id}: {reason}")]
    Decode {
        /// The event.
        id: EventId,
        /// What does not decode.
        reason: String,
    },
    /// An event was to be recorded on a handle without the audit key
    /// (ADR-101). Nothing is written: an event without its MAC would read as
    /// rewritten, so recording it unkeyed is refused, never done quietly.
    #[error("the audit key was not given, so no event is recorded without its MAC (ADR-101)")]
    KeyMissing,
    /// The audit key file does not parse ([`ChainKey::parse`]); the reason
    /// never quotes the file.
    #[error("the audit key file is not valid: {0}")]
    KeyInvalid(String),
    /// The log ends before the event the key says keyed events start after:
    /// events were deleted since the key was made.
    #[error(
        "the audit log ends at event {newest}, but its key was made when it reached event {after}: \
         events were deleted. Keep the file as evidence: move it aside and run `openmoat init` \
         to start a new log"
    )]
    KeyAhead {
        /// The newest event in the log.
        newest: EventId,
        /// Where the key says keyed events start after.
        after: EventId,
    },
    /// Event `after` the key starts from is no longer the one it was made
    /// after: the events before the key were rewritten.
    #[error(
        "event {after} of the audit log no longer has the hash it had when the audit key was \
         made: the events before the key were rewritten. Keep the file as evidence: move it \
         aside and run `openmoat init` to start a new log"
    )]
    KeyStartChanged {
        /// Where the key says keyed events start after.
        after: EventId,
    },
    /// The newest event comes after the key's start and has no hash: the
    /// chain was stripped from keyed events, and a new event would start a
    /// fresh chain on top of them.
    #[error(
        "event {newest} of the audit log has no hash although it was written after the audit key \
         was made: the chain was removed. Keep the file as evidence: move it aside and run \
         `openmoat init` to start a new log"
    )]
    KeyedEventUnhashed {
        /// The newest event in the log.
        newest: EventId,
    },
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl StoreError {
    /// This error as one at `step`: an `SQLite` failure is named by the step,
    /// any other error stays as it is.
    pub(super) fn at(self, step: Step) -> Self {
        match self {
            Self::Sqlite(error) => Self::At { step, error },
            other => other,
        }
    }

    /// Whether another connection held a lock this handle needed, and the
    /// wait for it ran out or was not taken (`SQLITE_BUSY`, `SQLITE_LOCKED`).
    #[must_use]
    pub fn is_busy(&self) -> bool {
        let (Self::Sqlite(error) | Self::At { error, .. }) = self else {
            return false;
        };
        matches!(
            error.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
        )
    }
}

/// `map_err` for an `SQLite` result at `step`.
pub(super) fn at(step: Step) -> impl Fn(rusqlite::Error) -> StoreError {
    move |error| StoreError::At { step, error }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        Self::Encode(error)
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
