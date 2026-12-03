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
//!
//! Every JSON message carries `v`, the protocol version ([`version`]). The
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
//! only through a [`Mask`].
//!
//! This crate opens no connection, reads no file and prints nothing.

#![warn(missing_docs)]
// A library reports to its caller; only the `openmoat` binary prints.
#![warn(clippy::print_stdout, clippy::print_stderr)]

pub mod approval;
pub mod decision;
pub mod enrol;
pub mod formats;
pub mod ids;
pub mod inventory;
pub mod keyed;
#[cfg(any(test, feature = "schema"))]
pub mod schema;
mod shaped;
pub mod team;
pub mod version;
pub mod witness;

pub use keyed::{CommandHash, OrgKey, SessionHash};
pub use version::{CURRENT, Refusal, Version};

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

#[cfg(test)]
mod tests;
