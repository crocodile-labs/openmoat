//! The protocol version every JSON message carries in `v` (ADR-152 decision
//! 3): `major.minor`, written as a string (`"1.0"`).
//!
//! Within a major version a change is additive: a new optional field or a new
//! message, never a removed, renamed or retyped field. So within a major the
//! newer side adapts (ADR-169 decision 1, amending ADR-152 decision 3): a
//! receiver reads its own minor version and every one before it, since an
//! older message is always a valid newer one, and a sender newer than its
//! receiver writes the receiver's version (it leaves out what that version
//! lacks). Another major, or a minor newer than the receiver's, is refused,
//! and the machine keeps enforcing locally.

use std::fmt;
use std::str::FromStr;

use crate::ProtocolError;

/// A protocol version, `major.minor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Version {
    /// A new major version is a new ADR; messages of another major are refused.
    pub major: u16,
    /// Raised by each additive change.
    pub minor: u16,
}

/// v1.0 (ADR-152).
pub const V1_0: Version = Version::new(1, 0);

/// v1.1 (ADR-153): opt-in additions, each off until a group of the Cloud
/// sink's `share:` turns it on.
pub const V1_1: Version = Version::new(1, 1);

/// v1.2 (ADR-169): check time on each event, answers given on the machine,
/// and the tokens written to a cache, each off until its group is on.
pub const V1_2: Version = Version::new(1, 2);

/// v1.3 (ADR-172): each agent's hook state, trust, liveness and config
/// files in the inventory. The approvals relay's messages are to share this
/// version.
pub const V1_3: Version = Version::new(1, 3);

/// v1.4 (ADR-179): the audit log's checkpoint verifier key in the
/// inventory, so the enrolled Cloud can witness the machine's checkpoints.
pub const V1_4: Version = Version::new(1, 4);

/// v1.5 (ADR-181): held calls answered through Cloud: a request's
/// `deny_only`, and the answers a machine polls for.
pub const V1_5: Version = Version::new(1, 5);

/// The version this build writes and reads: v1.5, reading 1.0 to 1.4 too.
pub const CURRENT: Version = V1_5;

/// Why a message's version is not read, or why two sides share none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Refusal {
    /// Another major version: a different protocol.
    #[error("a major version this side does not read")]
    UnknownMajor,
    /// The sender is too far behind: it must upgrade. No minor of the same
    /// major is refused this way since ADR-169; kept for a receiver's own
    /// policy and for the error's wording.
    #[error("more than one minor version behind; upgrade OpenMoat")]
    TooOld,
    /// The sender writes a minor version newer than the receiver reads.
    #[error("a minor version newer than the receiver reads")]
    TooNew,
}

impl Version {
    /// `major.minor`.
    #[must_use]
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    /// Whether a receiver at `self` reads a message at `sent`: its own minor
    /// version and every one before it of the same major.
    pub fn accepts(self, sent: Self) -> Result<(), Refusal> {
        if sent.major != self.major {
            Err(Refusal::UnknownMajor)
        } else if sent.minor > self.minor {
            Err(Refusal::TooNew)
        } else {
            Ok(())
        }
    }

    /// The version a sender whose newest is `self` writes to a receiver at
    /// `receiver`: its own when the receiver reads it, else the receiver's,
    /// older, which the sender writes by leaving out what came after it. The
    /// result is always one the receiver [`accepts`](Self::accepts).
    pub fn negotiate(self, receiver: Self) -> Result<Self, Refusal> {
        if self.major != receiver.major {
            return Err(Refusal::UnknownMajor);
        }
        Ok(if self.minor > receiver.minor {
            receiver
        } else {
            self
        })
    }

    /// The `v` of a JSON message, read before anything else in it, so a
    /// message of a version this side does not read is refused before its
    /// body is interpreted.
    pub fn of_message(json: &[u8]) -> Result<Self, ProtocolError> {
        #[derive(serde::Deserialize)]
        struct Head {
            v: Version,
        }
        serde_json::from_slice::<Head>(json)
            .map(|h| h.v)
            .map_err(|_| ProtocolError::Invalid {
                what: "message",
                why: "a JSON object with a string `v` of the form `major.minor`",
            })
    }

    /// [`of_message`](Self::of_message), refused unless [`CURRENT`] reads it.
    pub fn check_message(json: &[u8]) -> Result<Self, ProtocolError> {
        let sent = Self::of_message(json)?;
        CURRENT
            .accepts(sent)
            .map(|()| sent)
            .map_err(|refusal| ProtocolError::Version { sent, refusal })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl FromStr for Version {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = ProtocolError::Invalid {
            what: "Version",
            why: "`major.minor`, each a number without a sign or leading zero",
        };
        let number = |part: &str| {
            let plain = !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && (part == "0" || !part.starts_with('0'));
            plain.then(|| part.parse::<u16>().ok()).flatten()
        };
        let (major, minor) = s.split_once('.').ok_or(bad.clone())?;
        match (number(major), number(minor)) {
            (Some(major), Some(minor)) => Ok(Self { major, minor }),
            _ => Err(bad),
        }
    }
}

impl serde::Serialize for Version {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for Version {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(d)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(any(test, feature = "schema"))]
impl schemars::JsonSchema for Version {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Version".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "The protocol version, `major.minor` (ADR-152 decision 3).",
            "type": "string",
            "pattern": "^(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)$",
        })
    }
}
