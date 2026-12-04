//! Display names (ADR-153 decision 6): the readable name of a repository
//! (`acme/api`) or an MCP server, sent beside its keyed hash only when the
//! machine's accepted `delivery.yaml` says `share_names: true`.
//!
//! A [`DisplayName`] is text, so it is built only through [`DisplayName::masked`],
//! which takes a [`ShareNames`]: a value that only [`Share::parse`](crate::share::Share::parse)
//! makes, and only when that setting is on. A receiver reads one from JSON
//! through the same shape check.

use serde::{Deserialize, Serialize};

use crate::{Mask, ProtocolError};

/// The most characters of a display name.
pub const MAX_DISPLAY_NAME: usize = 100;

/// Proof that the sink's `share_names` is on: the only way to a
/// [`DisplayName`]. It has no public constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShareNames(pub(crate) ());

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '@' | '+' | '~' | '-')
}

fn separator(c: char) -> bool {
    matches!(c, '.' | '/' | ':')
}

/// Whether `text` has a display name's shape: 1 to 100 characters, words of
/// letters, digits, `_`, `@`, `+`, `~` and `-`, joined by single `.`, `/` or
/// `:`. So no `/` at either end, no `..`, no space or control character.
fn shaped(text: &str) -> bool {
    let count = text.chars().count();
    (1..=MAX_DISPLAY_NAME).contains(&count)
        && text
            .split(separator)
            .all(|word| !word.is_empty() && word.chars().all(word_char))
        && text.chars().all(|c| word_char(c) || separator(c))
}

/// The readable name of a repository or an MCP server, masked by the
/// machine. Only [`DisplayName::masked`] builds one on a sender.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DisplayName(String);

impl DisplayName {
    /// The pattern a display name matches; the schema adds `maxLength: 100`.
    pub const PATTERN: &'static str = "^[A-Za-z0-9_@+~-]+([./:][A-Za-z0-9_@+~-]+)*$";

    /// `text` through `mask`, when names are shared and the masked text has
    /// the shape; `None` otherwise: a name that does not fit is left out,
    /// never cut or escaped.
    pub fn masked(_names: &ShareNames, mask: &dyn Mask, text: &str) -> Option<Self> {
        let masked = mask.mask(text);
        shaped(&masked).then_some(Self(masked))
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[cfg(test)]
    pub(crate) fn check(text: &str) -> bool {
        shaped(text)
    }
}

impl std::fmt::Display for DisplayName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for DisplayName {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for DisplayName {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        if shaped(&text) {
            Ok(Self(text))
        } else {
            Err(serde::de::Error::custom(ProtocolError::Invalid {
                what: "DisplayName",
                why: "1 to 100 characters: words of letters, digits, `_`, `@`, `+`, `~` and `-` \
                      joined by single `.`, `/` or `:`",
            }))
        }
    }
}

#[cfg(any(test, feature = "schema"))]
impl schemars::JsonSchema for DisplayName {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "DisplayName".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A repository's or MCP server's readable name, sent only under `share_names: true`: 1 to 100 characters, words of letters, digits, `_`, `@`, `+`, `~` and `-` joined by single `.`, `/` or `:`.",
            "type": "string",
            "pattern": Self::PATTERN,
            "maxLength": MAX_DISPLAY_NAME,
        })
    }
}

/// The display names beside a call's hashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Names {
    /// The repository's path on its host (`acme/api`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<DisplayName>,
    /// The MCP server's configured name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_server: Option<DisplayName>,
}
