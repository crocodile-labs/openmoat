//! Keyed hashes (ADR-152 decision 4): HMAC-SHA-256 under the organisation's
//! key, which the machine holds and Cloud never receives. Equal commands hash
//! equal under one key, so a console can group them without reading them;
//! without the key nobody can test a guess against a hash.
//!
//! [`CommandHash`] and [`SessionHash`] have no constructor that takes a text:
//! a sender makes one only by hashing under an [`OrgKey`]. A receiver reads
//! one from JSON, where it must be 64 hex digits, which no text fits.

use openmoat_core::Action;
use ring::hmac;

use crate::ProtocolError;
use crate::shaped::{chars, hex, lower_hex, shaped};

/// Put in front of every command hash, so it never equals another use of
/// the key.
const COMMAND_DOMAIN: &[u8] = b"openmoat-cloud-command-v1\n";
/// Put in front of every session hash.
const SESSION_DOMAIN: &[u8] = b"openmoat-cloud-session-v1\n";
/// Put in front of every MCP server hash (ADR-153 decision 6).
const MCP_SERVER_DOMAIN: &[u8] = b"openmoat-cloud-mcp-server-v1\n";
/// Put in front of every held request's hash (ADR-169 decision 4).
const REQUEST_DOMAIN: &[u8] = b"openmoat-cloud-request-v1\n";
/// Put in front of every config file's digest (ADR-172).
const CONFIG_FILE_DOMAIN: &[u8] = b"openmoat-cloud-config-file-v1\n";

/// The organisation's HMAC key: 32 bytes made on the organisation's side and
/// installed on each machine by a person at enrolment. Its bytes cannot be
/// read back, and `Debug` shows none of them.
pub struct OrgKey {
    key: hmac::Key,
    /// The bytes, kept only as HKDF's input key for the repository key
    /// (`repository.rs`); never exposed.
    bytes: [u8; Self::LEN],
}

impl OrgKey {
    /// Bytes in a key.
    pub const LEN: usize = 32;

    /// The key `bytes`.
    #[must_use]
    pub fn new(bytes: &[u8; Self::LEN]) -> Self {
        Self {
            key: hmac::Key::new(hmac::HMAC_SHA256, bytes),
            bytes: *bytes,
        }
    }

    /// The key written as 64 hex digits, read back: how a key file holds it.
    pub fn from_hex(text: &str) -> Result<Self, ProtocolError> {
        let bytes =
            crate::shaped::unhex::<{ Self::LEN }>(text.trim()).ok_or(ProtocolError::Invalid {
                what: "OrgKey",
                why: "64 hex digits",
            })?;
        Ok(Self::new(&bytes))
    }

    pub(crate) fn input_key(&self) -> &[u8; Self::LEN] {
        &self.bytes
    }

    fn tag(&self, domain: &[u8], message: &[u8]) -> String {
        tag(&self.key, domain, message)
    }
}

/// HMAC-SHA-256 under `key` of `domain` then `message`, as hex.
pub(crate) fn tag(key: &hmac::Key, domain: &[u8], message: &[u8]) -> String {
    let mut context = hmac::Context::with_key(key);
    context.update(domain);
    context.update(message);
    hex(context.sign().as_ref())
}

impl std::fmt::Debug for OrgKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OrgKey(..)")
    }
}

shaped!(
    /// The keyed hash of what a call does: HMAC-SHA-256 under the
    /// organisation's key of the call's action as OpenMoat records it (its
    /// JSON: a shell action's command line, a file action's path, a fetch's
    /// URL, an MCP call's name and the paths and hosts it names).
    CommandHash,
    "HMAC-SHA-256 of the call's action under the organisation's key: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, lower_hex)
);

impl CommandHash {
    /// The hash of `action` under `key`.
    pub fn of(key: &OrgKey, action: &Action) -> Result<Self, ProtocolError> {
        let json =
            serde_json::to_vec(action).map_err(|_| ProtocolError::Encode("the call's action"))?;
        Self::checked(key.tag(COMMAND_DOMAIN, &json))
    }
}

shaped!(
    /// The keyed hash of the agent's session id: calls of one session group
    /// together, and the id itself, which the agent's host chose, is never
    /// sent.
    SessionHash,
    "HMAC-SHA-256 of the session id under the organisation's key: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, lower_hex)
);

impl SessionHash {
    /// The hash of `session_id` under `key`.
    pub fn of(key: &OrgKey, session_id: &str) -> Result<Self, ProtocolError> {
        Self::checked(key.tag(SESSION_DOMAIN, session_id.as_bytes()))
    }
}

shaped!(
    /// The keyed hash of an MCP server's name as the agent's configuration
    /// names it (ADR-153 decision 6): calls to one server group together,
    /// and the name itself is not sent.
    McpServerHash,
    "HMAC-SHA-256 of an MCP server's name under the organisation's key: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, lower_hex)
);

impl McpServerHash {
    /// The hash of the server named `name` under `key`.
    pub fn of(key: &OrgKey, name: &str) -> Result<Self, ProtocolError> {
        Self::checked(key.tag(MCP_SERVER_DOMAIN, name.as_bytes()))
    }
}

shaped!(
    /// The keyed hash of a held call's request id (ADR-169 decision 4): the
    /// answers to one request group together, and the id, which the machine
    /// keeps in its own approval files, is not sent.
    RequestHash,
    "HMAC-SHA-256 of a held call's request id under the organisation's key: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, lower_hex)
);

impl RequestHash {
    /// The hash of the request id `id` under `key`.
    pub fn of(key: &OrgKey, id: &str) -> Result<Self, ProtocolError> {
        Self::checked(key.tag(REQUEST_DOMAIN, id.as_bytes()))
    }
}

shaped!(
    /// The keyed digest of an agent's config file (v1.3, group `identities`,
    /// ADR-172): equal files give equal digests under one key, so a console
    /// can say a file is the same as on other machines, or changed, without
    /// the file. Keyed rather than a plain SHA-256, so nobody without the
    /// key can confirm a guess of a small file's contents.
    ConfigDigest,
    "HMAC-SHA-256 of a config file's pinned bytes under the organisation's key: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, lower_hex)
);

impl ConfigDigest {
    /// The digest of a config file's `bytes`, as the policy lock digests
    /// them, under `key`.
    pub fn of(key: &OrgKey, bytes: &[u8]) -> Result<Self, ProtocolError> {
        Self::checked(key.tag(CONFIG_FILE_DOMAIN, bytes))
    }
}

#[cfg(test)]
pub(crate) fn checks() -> Vec<crate::shaped::Check> {
    vec![
        ("ConfigDigest", ConfigDigest::PATTERN, |s| {
            ConfigDigest::checked(s.to_owned()).is_ok()
        }),
        ("RequestHash", RequestHash::PATTERN, |s| {
            RequestHash::checked(s.to_owned()).is_ok()
        }),
        ("McpServerHash", McpServerHash::PATTERN, |s| {
            McpServerHash::checked(s.to_owned()).is_ok()
        }),
        ("CommandHash", CommandHash::PATTERN, |s| {
            CommandHash::checked(s.to_owned()).is_ok()
        }),
        ("SessionHash", SessionHash::PATTERN, |s| {
            SessionHash::checked(s.to_owned()).is_ok()
        }),
    ]
}
