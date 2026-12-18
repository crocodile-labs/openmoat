//! What protocol v1.1 adds about a session (ADR-153 decisions 3, 4, 5 and 7),
//! each sent only when its group is on (`share.rs`):
//!
//! - [`TaintStep`] (group `taint`): a call that made its session stricter;
//! - [`ShadowMatch`] (group `team`): a team bundle's shadow rule that matched;
//! - [`SessionEvent`] (group `sessions`): a session's start or end;
//! - [`SessionUsage`] (group `usage`): a model's token totals so far.
//!
//! None holds text: kinds and causes are closed lists, rules are rule ids,
//! the model is a shaped [`ModelName`], the rest numbers and booleans.

use openmoat_core::Verdict;
use serde::{Deserialize, Serialize};

use crate::ids::{AgentId, ModelName, RuleId};
use crate::keyed::SessionHash;

/// How a call tainted its session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TaintKind {
    /// It read secret material.
    SecretRead,
    /// It read untrusted content: a fetch, an MCP call, a search.
    UntrustedContent,
    /// It brought in text a later call repeats (ADR-057).
    InjectedInput,
}

/// A call that made its session stricter for later calls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TaintStep {
    /// What it did.
    pub kind: TaintKind,
    /// The rule that named the source (`secrets-paths`, the rule that
    /// decided the fetch). Never the path, URL or text itself.
    pub rule: RuleId,
}

/// A team bundle's shadow rule that matched a call, and what it would have
/// decided (ADR-155 decision 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ShadowMatch {
    /// The shadow rule's id.
    pub rule: RuleId,
    /// The verdict it would have given.
    #[cfg_attr(
        any(test, feature = "schema"),
        schemars(with = "crate::decision::VerdictSchema")
    )]
    pub would: Verdict,
}

/// A session's start or its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SessionEdge {
    /// It started.
    Start,
    /// It ended.
    End,
}

/// Why a session started or ended: the host's own reason mapped to this
/// closed list; an unknown one is `other`, never passed through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SessionCause {
    /// Start: the agent started.
    Startup,
    /// Start: a session was resumed.
    Resume,
    /// Start or end: the conversation was cleared.
    Clear,
    /// Start: the conversation was compacted.
    Compact,
    /// Start: the host sends no session event; the first call seen.
    FirstCall,
    /// End: the person logged out.
    Logout,
    /// End: the agent exited.
    Exit,
    /// End: any other reason.
    Other,
}

/// A session started or ended (group `sessions`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SessionEvent {
    /// The session's keyed hash, as on its calls.
    pub session: SessionHash,
    /// The agent.
    pub agent: AgentId,
    /// When, in milliseconds since 1970.
    pub ts_ms: i64,
    /// Start or end.
    pub edge: SessionEdge,
    /// Why.
    pub cause: SessionCause,
    /// Whether the session's calls come through `openmoat run` (ADR-028).
    pub under_run: bool,
    /// Whether `sandbox.strict` is in force (ADR-149).
    pub strict: bool,
}

/// The tokens a session used with one model so far, as running totals
/// (group `usage`, ADR-167): a machine sends one per model the session used,
/// each time with the totals to date, so a batch sent twice counts nothing
/// twice and a lost one loses nothing. A count the host does not report is
/// absent, never zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SessionUsage {
    /// The session's keyed hash.
    pub session: SessionHash,
    /// The agent.
    pub agent: AgentId,
    /// When, in milliseconds since 1970.
    pub ts_ms: i64,
    /// The model these totals are for, when the host names one that fits
    /// the shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelName>,
    /// Input tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<u64>,
    /// Output tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<u64>,
    /// Tokens read from a cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached: Option<u64>,
    /// Reasoning tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<u64>,
    /// v1.2: of `input`, the tokens written to a cache (Claude Code's cache
    /// creation); `input` counts them too, as it does at 1.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<u64>,
}
