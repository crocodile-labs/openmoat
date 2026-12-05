//! What the API answers: the shapes of the console's `ConsoleData`
//! (`packages/console/src/data/types.ts`), field for field, in camelCase.
//! Every string is shown by the console as text. A call's text is in a
//! [`CallText::Text`] only when the person ran `openmoat serve --full-text`;
//! otherwise every call, session and MCP server is a keyed hash of
//! `openmoat-protocol`'s shape (64 lowercase hex digits), as in Cloud.
//!
//! The types derive `JsonSchema` in the tests only, which generate the
//! committed `openapi.json` from them.

mod activity;
mod control;
mod machine;

pub use activity::*;
pub use control::*;
pub use machine::*;

use openmoat_core::Kind;
use serde::Serialize;

/// Milliseconds since the Unix epoch.
pub type Millis = i64;

/// OpenMoat's four verdicts (docs/POLICY.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Allow,
    Defer,
    Review,
    Deny,
}

impl Verdict {
    /// The four, in the order the console counts them.
    pub const ALL: [Self; 4] = [Self::Allow, Self::Defer, Self::Review, Self::Deny];

    /// The verdict as the policy and the query name it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Defer => "defer",
            Self::Review => "review",
            Self::Deny => "deny",
        }
    }

    /// The verdict `text` names, if any.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == text)
    }

    /// The core's verdict as the console names it.
    #[must_use]
    pub fn of(verdict: openmoat_core::Verdict) -> Self {
        match verdict {
            openmoat_core::Verdict::Allow => Self::Allow,
            openmoat_core::Verdict::Review => Self::Review,
            openmoat_core::Verdict::Deny => Self::Deny,
            // `Defer`, and any verdict a later core adds: the agent decides.
            _ => Self::Defer,
        }
    }
}

/// The kind of tool a call used, as policy files name it (`shell`,
/// `fs.read`, `mcp`): `openmoat_core::Kind`'s names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolKind(pub Kind);

impl Serialize for ToolKind {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0.as_str())
    }
}

#[cfg(test)]
impl schemars::JsonSchema for ToolKind {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ToolKind".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
        schemars::json_schema!({ "type": "string", "enum": kinds })
    }
}

/// The time range of an analytics, usage or sessions query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Range {
    #[serde(rename = "24h")]
    Day,
    #[serde(rename = "7d")]
    Week,
    #[serde(rename = "30d")]
    Month,
    #[serde(rename = "90d")]
    Quarter,
}

impl Range {
    pub const ALL: [Self; 4] = [Self::Day, Self::Week, Self::Month, Self::Quarter];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "24h",
            Self::Week => "7d",
            Self::Month => "30d",
            Self::Quarter => "90d",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.as_str() == text)
    }

    /// The range's length in milliseconds.
    #[must_use]
    pub fn millis(self) -> i64 {
        const HOUR: i64 = 60 * 60 * 1000;
        match self {
            Self::Day => 24 * HOUR,
            Self::Week => 7 * 24 * HOUR,
            Self::Month => 30 * 24 * HOUR,
            Self::Quarter => 90 * 24 * HOUR,
        }
    }
}

/// What the console may show of a call: its masked text (full text on), or
/// its keyed hash (the default, metadata only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "shown", rename_all = "lowercase")]
pub enum CallText {
    Text {
        text: String,
        cut: bool,
        redacted: bool,
    },
    Hash {
        hash: String,
    },
}

/// How an agent is protected on this machine (inventory v1's tier).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Protection {
    HookAndOsSandbox,
    OpenmoatRun,
    HookOnly,
    None,
}

impl Protection {
    pub const ALL: [Self; 4] = [
        Self::HookAndOsSandbox,
        Self::OpenmoatRun,
        Self::HookOnly,
        Self::None,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HookAndOsSandbox => "hook-and-os-sandbox",
            Self::OpenmoatRun => "openmoat-run",
            Self::HookOnly => "hook-only",
            Self::None => "none",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == text)
    }
}

/// A named count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Count {
    pub name: String,
    pub count: u64,
}

/// Counts per verdict.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct VerdictCounts {
    pub allow: u64,
    pub defer: u64,
    pub review: u64,
    pub deny: u64,
}

impl VerdictCounts {
    /// Count one more `verdict`.
    pub fn add(&mut self, verdict: Verdict) {
        match verdict {
            Verdict::Allow => self.allow += 1,
            Verdict::Defer => self.defer += 1,
            Verdict::Review => self.review += 1,
            Verdict::Deny => self.deny += 1,
        }
    }
}

/// The body of every error: what went wrong, for the console to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ErrorBody {
    /// The error's code (`ApiError::code`): one of `spec/facts/errors.json`'s codes.
    pub error: String,
    pub message: String,
}
