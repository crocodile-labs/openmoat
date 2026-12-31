//! `openmoat-protocol`: every message an OpenMoat machine may send to OpenMoat
//! Cloud, or read from it, and nothing else (ADR-152, the human-readable spec
//! in `spec/protocol/README.md`).
//!
//! - [`decision`]: decision events from `openmoat audit deliver`, in the
//!   metadata-only form ([`decision::MetadataEvent`], the default) or with the
//!   call's masked text ([`decision::FullEvent`], opt-in per machine).
//! - [`inventory`]: one machine's state, from `openmoat inventory --deliver`.
//! - [`witness`]: a checkpoint and its witness request and answer, in C2SP
//!   `tlog-witness` text.
//! - [`enrol`]: the device-code exchange (RFC 8628) that gives a machine its
//!   token.
//! - [`approval`]: a held call's approval request and the answer bound to its
//!   call digest.
//! - [`team`]: the descriptor of a team bundle a machine fetches.
//! - v1.1 (ADR-153): [`session`] (taint steps, shadow matches, session
//!   start and end, model and token usage), [`repository`] (repository
//!   hashes under the HKDF-derived repository key), [`names`] (display
//!   names), [`report`] (`team-apply-report`, `check-diff-report`,
//!   `machine-leave`), and [`share`], the groups a sink's `share:` turns on
//!   and the limit that takes out the rest.
//! - v1.2 (ADR-169): each event's check time, [`held`] (answers given on the
//!   machine) and the tokens a session wrote to a cache, each behind a
//!   group of `share:` too.
//! - [`discovery`] (ADR-170): what a Cloud says about itself, read with no
//!   token: where its Hosted MCP server is, and (ADR-173) the newest message
//!   version it reads, which an enrolled machine raises its own to.
//! - v1.3 (ADR-172): each agent's hook state, trust, liveness, Hosted MCP
//!   connection and config files in the inventory ([`inventory::ConfigFile`]),
//!   files named by their host spec's base name only, never a path.
//! - v1.4 (ADR-179): the audit log's checkpoint verifier key in the
//!   inventory ([`witness::AuditVerifierKey`]), a public key only, so the
//!   enrolled Cloud can witness the machine's checkpoints.
//! - v1.5 (ADR-181): held calls answered through Cloud: an approval
//!   request's `deny_only`, and [`approval::ApprovalAnswers`], what a
//!   machine reads when it polls Cloud for the answers to its requests.
//!
//! Every JSON message carries `v`, the protocol version ([`version`]), but
//! the discovery document, which has its own whole-number `version`. The
//! Rust types are the definition: the JSON Schemas under
//! `spec/protocol/v1/` are generated from them (the `schema` feature, and the
//! crate's tests, which fail when the committed schemas differ).
//!
//! **Metadata only, by type.** A metadata-only event is built from types that
//! cannot hold a command's text, a path, a host name, a file's contents or a
//! secret: the command and the session are keyed hashes ([`keyed`]) made only
//! by HMAC-SHA-256 under the organisation's key, the agent is a static id, the
//! rules are rule ids, the rest enums, numbers and times. Text leaves only
//! through [`decision::FullText`] and [`approval::ShownText`], which are built
//! only through a [`Mask`]. Two shaped exceptions carry a host's or a
//! person's text, each short and of a closed alphabet: [`ids::ModelName`]
//! (group `usage`) and [`names::DisplayName`] (built only under
//! `share_names: true`, through a [`Mask`]).
//!
//! This crate opens no connection, reads no file and prints nothing.

#![warn(missing_docs)]
// A library reports to its caller; only the `openmoat` binary prints.
#![warn(clippy::print_stdout, clippy::print_stderr)]

pub mod approval;
pub mod decision;
pub mod discovery;
pub mod enrol;
pub mod formats;
pub mod held;
pub mod ids;
pub mod inventory;
pub mod keyed;
pub mod names;
pub mod report;
pub mod repository;
#[cfg(any(test, feature = "schema"))]
pub mod schema;
pub mod session;
mod shaped;
pub mod share;
pub mod team;
pub mod version;
pub mod witness;

pub use keyed::{CommandHash, ConfigDigest, McpServerHash, OrgKey, RequestHash, SessionHash};
pub use share::{Group, Limit, Message, Share};
pub use version::{CURRENT, Refusal, V1_0, V1_1, V1_2, V1_3, V1_4, V1_5, Version};

/// Masks the secrets in a text before it may leave the machine: the audit
/// log's redaction and the values the machine knows are secret. The CLI
/// implements it over `openmoat_audit::KnownSecrets`; this crate only calls it,
/// so no text reaches a message unmasked.
pub trait Mask {
    /// `text` with every secret in it replaced.
    fn mask(&self, text: &str) -> String;
}

/// Why a message or one of its values could not be built or read.
///
/// No variant carries the refused value: it may be the very text a message
/// must not carry.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ProtocolError {
    /// A value does not have the shape its type allows.
    #[error("not a valid {what}: {why}")]
    Invalid {
        /// The type.
        what: &'static str,
        /// What the shape is.
        why: &'static str,
    },
    /// A value could not be encoded.
    #[error("could not encode {0}")]
    Encode(&'static str),
    /// A message's protocol version is one the receiver does not read.
    #[error("protocol version {sent}: {refusal}")]
    Version {
        /// The message's version.
        sent: Version,
        /// Why it is refused.
        refusal: Refusal,
    },
    /// A C2SP text message is malformed.
    #[error("malformed witness message: {0}")]
    Witness(&'static str),
}

/// A JSON message a machine receives, read: its `v` first, refused unless
/// [`CURRENT`] reads it, then its body as `T`. The error never repeats the
/// body.
pub fn read_message<T: serde::de::DeserializeOwned>(json: &[u8]) -> Result<T, ProtocolError> {
    Version::check_message(json)?;
    serde_json::from_slice(json).map_err(|_| ProtocolError::Invalid {
        what: "message",
        why: "a message of the type expected, with only the fields it defines",
    })
}

#[cfg(test)]
mod tests;
