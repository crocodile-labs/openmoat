//! The protocol version every JSON message carries in `v` (ADR-152 decision
//! 3): `major.minor`, written as a string (`"1.0"`).
//!
//! Within a major version a change is additive: a new optional field or a new
//! message, never a removed, renamed or retyped field. A receiver reads its
//! own minor version and the one before it; a sender newer than its receiver
//! by one minor writes the receiver's version (it leaves out what that version
//! lacks). Anything further apart is refused, and the machine keeps enforcing
//! locally: a machine more than one minor behind is told to upgrade.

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

/// The version this build writes and reads: v1.1, reading 1.0 too.
pub const CURRENT: Version = V1_1;

/// Why a message's version is not read, or why two sides share none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Refusal {
    /// Another major version: a different protocol.
    #[error("a major version this side does not read")]
    UnknownMajor,
    /// The sender is more than one minor version behind: it must upgrade.
    #[error("more than one minor version behind; upgrade OpenMoat")]
    TooOld,
    /// The sender is more than one minor version ahead of the receiver.
    #[error("more than one minor version ahead of the receiver")]
    TooNew,
}

impl Version {
    /// `major.minor`.
    #[must_use]
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    /// Whether a receiver at `self` reads a message at `sent`: its own minor
    /// version and the one before it.
    pub fn accepts(self, sent: Self) -> Result<(), Refusal> {
        if sent.major != self.major {
            Err(Refusal::UnknownMajor)
        } else if sent.minor > self.minor {
            Err(Refusal::TooNew)
        } else if self.minor - sent.minor > 1 {
            Err(Refusal::TooOld)
        } else {
            Ok(())
        }
    }

    /// The version a sender whose newest is `self` writes to a receiver at
    /// `receiver`: its own when the receiver reads it, else the receiver's
    /// when that is one minor older. The result is always one the receiver
    /// [`accepts`](Self::accepts).
    pub fn negotiate(self, receiver: Self) -> Result<Self, Refusal> {
        if self.major != receiver.major {
            return Err(Refusal::UnknownMajor);
        }
        if self.minor > receiver.minor {
            return if self.minor - receiver.minor > 1 {
                Err(Refusal::TooNew)
            } else {
                Ok(receiver)
            };
        }
        receiver.accepts(self).map(|()| self)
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
