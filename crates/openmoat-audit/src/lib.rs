//! Local audit log: every decision the kernel makes, append-only, redacted.
//!
//! One `SQLite` file in WAL mode. Several `moat guard` processes may write at
//! once (parallel tool calls, several agents), so each write is one short
//! `BEGIN IMMEDIATE` transaction with a busy timeout: it reads the newest event's
//! hash and appends the next event linked to it, so the hash chain never forks.

#![warn(missing_docs)]
// A library reports to its caller; only the `moat` binary prints.
#![warn(clippy::print_stdout, clippy::print_stderr)]

mod checkpoint;
#[cfg(feature = "store")]
pub mod delivery;
#[cfg(feature = "store")]
mod key;
#[cfg(feature = "store")]
mod query;
#[cfg(feature = "store")]
mod redact;
#[cfg(feature = "store")]
mod store;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use checkpoint::{
    Checkpoint, CheckpointCheck, CheckpointError, Cosignature, MAX_COSIGNATURES, MAX_PROOF,
    ORIGIN_PREFIX, SigningKey, VerifierKey, WitnessKey, WitnessSigner, add_checkpoint_request,
    consistency_proof, cosignature_lines, cosignatures, root_of, verify_consistency,
    with_cosignatures,
};
#[cfg(feature = "store")]
pub use checkpoint::{Frontier, check_export};
#[cfg(feature = "store")]
pub use key::{ChainKey, hmac_sha256};
#[cfg(feature = "store")]
pub use query::{LEDGER_HOST, LEDGER_SESSION, SessionSummary, Summary, is_ledger};
#[cfg(feature = "store")]
pub use redact::{KnownSecrets, MIN_SECRET_LEN, TOKEN_SHAPES, redact, redact_value, token_shape};
#[cfg(feature = "store")]
pub use store::{
    AnchorCheck, BreakKind, Cached, ChainBreak, ChainHead, ChainReport, Event, EventId,
    ExportBreak, ExportFilter, ExportFormat, ExportReport, ExportedEvent, Exposure, FileLabelKind,
    FileLabels, FileProvenance, GENESIS, HeldAnswer, HeldForReview, HeldOutcome,
    MAX_INJECTED_PER_SESSION, MAX_LABELLED_FILES, MAX_PUSH_COMMITS, MCP_FLOW_MAX_AGE_MS,
    MCP_FLOW_SESSION_ROWS, MCP_TICKET_MAX_AGE_MS, NewEvent, NewFileLabels, NewInjected,
    NewProvenance, NewTicket, PhaseTimes, ProvenanceKind, Push, RAN_AFTER_REVIEW_TOOL,
    RecordedWrite, RuleSeen, SHOWN_PREFIX, SessionMark, SessionWrite, StartedSession, Step, Store,
    StoreError, Ticket, Written, verify_export, verify_export_keyed,
};
